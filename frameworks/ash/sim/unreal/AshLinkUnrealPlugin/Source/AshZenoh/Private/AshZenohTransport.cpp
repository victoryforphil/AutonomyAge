#include "AshZenohTransport.h"

#include "Containers/StringConv.h"

THIRD_PARTY_INCLUDES_START
#include <zenoh.h>
THIRD_PARTY_INCLUDES_END

namespace AshZenoh
{
namespace
{
FString FromUtf8(const char* Data, size_t Length)
{
	const FUTF8ToTCHAR Converted(Data, static_cast<int32>(Length));
	return FString::ConstructFromPtrSize(Converted.Get(), Converted.Length());
}

FString FromString(const z_loaned_string_t* Text)
{
	return FromUtf8(z_string_data(Text), z_string_len(Text));
}

/** Parses a canonical key expression. The view borrows Storage. */
bool ParseKey(const FString& Key, TArray<ANSICHAR>& Storage, z_view_keyexpr_t& Out, FString& OutError)
{
	const FTCHARToUTF8 Utf8(*Key, Key.Len());
	Storage.Append(reinterpret_cast<const ANSICHAR*>(Utf8.Get()), Utf8.Length());
	if (Storage.IsEmpty() || Storage.Contains('\0') || z_view_keyexpr_from_substr(&Out, Storage.GetData(), Storage.Num()) != Z_OK)
	{
		OutError = FString::Printf(TEXT("invalid key expression '%s'"), *Key);
		return false;
	}
	return true;
}

FString JsonList(const TArray<FString>& Values)
{
	TArray<FString> Quoted;
	for (const FString& Value : Values)
	{
		Quoted.Add(FString::Printf(TEXT("\"%s\""), *Value.ReplaceCharWithEscapedChar()));
	}
	return FString::Printf(TEXT("[%s]"), *FString::Join(Quoted, TEXT(",")));
}

bool Insert(z_owned_config_t& Config, const char* Path, const FString& Json, FString& OutError)
{
	if (zc_config_insert_json5(z_config_loan_mut(&Config), Path, TCHAR_TO_UTF8(*Json)) != Z_OK)
	{
		OutError = FString::Printf(TEXT("invalid Zenoh setting %s = %s"), UTF8_TO_TCHAR(Path), *Json);
		return false;
	}
	return true;
}

struct FCallbackContext
{
	int32 MaxPayloadBytes;
	FTransport::FOnSample OnSample;
	FTransport::FOnOversize OnOversize;
};

void HandleSample(z_loaned_sample_t* Sample, void* Opaque)
{
	const FCallbackContext& Context = *static_cast<FCallbackContext*>(Opaque);
	const z_loaned_bytes_t* Bytes = z_sample_payload(Sample);
	const size_t Length = z_bytes_len(Bytes);
	if (Length > static_cast<size_t>(Context.MaxPayloadBytes))
	{
		Context.OnOversize();
		return;
	}

	TArray<uint8> Payload;
	Payload.SetNumUninitialized(static_cast<int32>(Length));
	z_bytes_reader_t Reader = z_bytes_get_reader(Bytes);
	z_bytes_reader_read(&Reader, Payload.GetData(), Length);

	z_view_string_t Key;
	z_keyexpr_as_view_string(z_sample_keyexpr(Sample), &Key);
	z_owned_string_t Encoding;
	z_encoding_to_string(z_sample_encoding(Sample), &Encoding);
	FString EncodingText = FromString(z_string_loan(&Encoding));
	z_string_drop(z_string_move(&Encoding));

	Context.OnSample(FromString(z_view_string_loan(&Key)), MoveTemp(EncodingText), MoveTemp(Payload));
}

/** Zenoh calls this once no further sample callbacks can run. */
void DropContext(void* Opaque)
{
	delete static_cast<FCallbackContext*>(Opaque);
}
}

struct FTransport::FImpl
{
	z_owned_session_t Session;
	TMap<uint32, z_owned_subscriber_t> Subscribers;
	uint32 NextId = 1;
};

FTransport::FTransport(TUniquePtr<FImpl>&& InImpl) : Impl(MoveTemp(InImpl)) {}

TUniquePtr<FTransport> FTransport::Open(const FAshZenohSessionConfig& Config, FString& OutError)
{
	if (Config.ConnectEndpoints.IsEmpty() && Config.ListenEndpoints.IsEmpty())
	{
		OutError = TEXT("set at least one connect or listen endpoint");
		return nullptr;
	}

	z_owned_config_t Native;
	if (z_config_default(&Native) != Z_OK)
	{
		OutError = TEXT("could not create a Zenoh configuration");
		return nullptr;
	}

	const bool bRequire = Config.bRequireConnection && !Config.ConnectEndpoints.IsEmpty();
	const int32 Timeout = FMath::Clamp(Config.ConnectTimeoutMs, 100, 30000);
	const bool bConfigured = Insert(Native, "mode", TEXT("\"peer\""), OutError)
		&& Insert(Native, "scouting/multicast/enabled", TEXT("false"), OutError)
		&& Insert(Native, "connect/endpoints", JsonList(Config.ConnectEndpoints), OutError)
		&& Insert(Native, "listen/endpoints", JsonList(Config.ListenEndpoints), OutError)
		&& Insert(Native, "connect/timeout_ms", FString::FromInt(bRequire ? Timeout : 0), OutError)
		&& Insert(Native, "connect/exit_on_failure", bRequire ? TEXT("true") : TEXT("false"), OutError);
	if (!bConfigured)
	{
		z_config_drop(z_config_move(&Native));
		return nullptr;
	}

	TUniquePtr<FImpl> Impl = MakeUnique<FImpl>();
	const z_result_t Result = z_open(&Impl->Session, z_config_move(&Native), nullptr);
	if (Result != Z_OK)
	{
		OutError = FString::Printf(TEXT("could not open a Zenoh session (error %d); check that the endpoints are valid and reachable: connect=%s listen=%s"),
			Result, *JsonList(Config.ConnectEndpoints), *JsonList(Config.ListenEndpoints));
		return nullptr;
	}
	return TUniquePtr<FTransport>(new FTransport(MoveTemp(Impl)));
}

FTransport::~FTransport()
{
	for (TPair<uint32, z_owned_subscriber_t>& Pair : Impl->Subscribers)
	{
		z_undeclare_subscriber(z_subscriber_move(&Pair.Value));
	}
	Impl->Subscribers.Empty();
	z_close(z_session_loan_mut(&Impl->Session), nullptr);
	z_session_drop(z_session_move(&Impl->Session));
}

uint32 FTransport::Subscribe(const FString& KeyExpression, int32 MaxPayloadBytes, FOnSample OnSample, FOnOversize OnOversize, FString& OutError)
{
	TArray<ANSICHAR> Storage;
	z_view_keyexpr_t Key;
	if (!ParseKey(KeyExpression, Storage, Key, OutError))
	{
		return 0;
	}

	z_owned_closure_sample_t Closure;
	z_closure_sample(&Closure, &HandleSample, &DropContext,
		new FCallbackContext{ MaxPayloadBytes, MoveTemp(OnSample), MoveTemp(OnOversize) });

	z_owned_subscriber_t Subscriber;
	const z_result_t Result = z_declare_subscriber(z_session_loan(&Impl->Session), &Subscriber,
		z_view_keyexpr_loan(&Key), z_closure_sample_move(&Closure), nullptr);
	if (Result != Z_OK)
	{
		OutError = FString::Printf(TEXT("could not subscribe to '%s' (error %d)"), *KeyExpression, Result);
		return 0;
	}
	const uint32 Id = Impl->NextId++;
	Impl->Subscribers.Add(Id, Subscriber);
	return Id;
}

void FTransport::Unsubscribe(uint32 Id)
{
	z_owned_subscriber_t Subscriber;
	if (Impl->Subscribers.RemoveAndCopyValue(Id, Subscriber))
	{
		z_undeclare_subscriber(z_subscriber_move(&Subscriber));
	}
}

bool FTransport::PutJson(const FString& Key, TConstArrayView<uint8> Payload, FString& OutError)
{
	if (Key.Contains(TEXT("*")) || Key.Contains(TEXT("$")))
	{
		OutError = FString::Printf(TEXT("publish key '%s' must not contain wildcards"), *Key);
		return false;
	}
	TArray<ANSICHAR> Storage;
	z_view_keyexpr_t KeyView;
	if (!ParseKey(Key, Storage, KeyView, OutError))
	{
		return false;
	}

	z_owned_bytes_t Bytes;
	z_bytes_copy_from_buf(&Bytes, Payload.GetData(), Payload.Num());
	z_owned_encoding_t Encoding;
	z_encoding_clone(&Encoding, z_encoding_application_json());
	z_put_options_t Options;
	z_put_options_default(&Options);
	Options.encoding = z_encoding_move(&Encoding);

	const z_result_t Result = z_put(z_session_loan(&Impl->Session), z_view_keyexpr_loan(&KeyView), z_bytes_move(&Bytes), &Options);
	if (Result != Z_OK)
	{
		OutError = FString::Printf(TEXT("publish to '%s' failed (error %d)"), *Key, Result);
		return false;
	}
	return true;
}
}

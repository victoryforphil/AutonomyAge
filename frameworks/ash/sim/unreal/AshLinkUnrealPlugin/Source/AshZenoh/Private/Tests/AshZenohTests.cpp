#include "AshZenohInbox.h"
#include "AshZenohTransport.h"
#include "AshZenohValidate.h"
#include "HAL/PlatformProcess.h"
#include "Misc/AutomationTest.h"

#if WITH_DEV_AUTOMATION_TESTS

// Runtime checks that also run in packaged Development builds.
namespace
{
constexpr EAutomationTestFlags TestFlags =
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::ClientContext | EAutomationTestFlags::ProductFilter;

bool Valid(const ANSICHAR* Text)
{
	FString Error;
	return AshZenoh::ValidateJson(MakeArrayView(reinterpret_cast<const uint8*>(Text), FCStringAnsi::Strlen(Text)), Error);
}

bool WaitFor(TFunctionRef<bool()> Ready, double Seconds = 5.0)
{
	const double End = FPlatformTime::Seconds() + Seconds;
	while (!Ready())
	{
		if (FPlatformTime::Seconds() > End)
		{
			return false;
		}
		FPlatformProcess::Sleep(0.01f);
	}
	return true;
}

FAshZenohSessionConfig Listener(const FString& Endpoint)
{
	FAshZenohSessionConfig Config;
	Config.ConnectEndpoints.Empty();
	Config.ListenEndpoints = { Endpoint };
	return Config;
}

FAshZenohSessionConfig Dialer(const FString& Endpoint)
{
	FAshZenohSessionConfig Config;
	Config.ConnectEndpoints = { Endpoint };
	Config.ListenEndpoints.Empty();
	return Config;
}

FString LocalEndpoint()
{
	return FString::Printf(TEXT("tcp/127.0.0.1:%d"), FMath::RandRange(20000, 29999));
}

uint32 Collect(AshZenoh::FTransport& Transport, const FString& Key, const TSharedRef<AshZenoh::FInbox>& Inbox, int32 MaxPayload = 1024)
{
	FString Error;
	return Transport.Subscribe(Key, MaxPayload,
		[Inbox](FString&& SampleKey, FString&& Encoding, TArray<uint8>&& Payload)
		{
			AshZenoh::FSample Sample;
			Sample.Key = MoveTemp(SampleKey);
			Sample.Encoding = MoveTemp(Encoding);
			Sample.Payload = MoveTemp(Payload);
			Inbox->Push(MoveTemp(Sample));
		},
		[Inbox]() { Inbox->Reject(); }, Error);
}

bool Put(AshZenoh::FTransport& Transport, const FString& Key, const ANSICHAR* Text)
{
	FString Error;
	return Transport.PutJson(Key, MakeArrayView(reinterpret_cast<const uint8*>(Text), FCStringAnsi::Strlen(Text)), Error);
}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohJsonValidationTest, "AshZenoh.Runtime.JsonValidation", TestFlags)

bool FAshZenohJsonValidationTest::RunTest(const FString&)
{
	for (const ANSICHAR* Text : { "{}", "[]", " {\"a\":[1,-2.5e+3,true,false,null,\"\\u00e9\\n\"]} ", "\"\xF0\x9F\x9A\x80\"", "0", "null" })
	{
		TestTrue(FString::Printf(TEXT("accepts %s"), UTF8_TO_TCHAR(Text)), Valid(Text));
	}
	for (const ANSICHAR* Text : { "", "{", "{a:1}", "{\"a\":1,}", "[1,]", "01", "1.", "+1", "NaN", "nan", "inf", "Infinity",
		"{} {}", "\"\t\"", "\"\\x\"", "\"\\u12\"", "\"\xC0\xAF\"", "\"\xED\xA0\x80\"", "\"\xFF\"", "\"\xE2\x82\"", "tru" })
	{
		TestFalse(FString::Printf(TEXT("rejects %s"), UTF8_TO_TCHAR(Text)), Valid(Text));
	}
	const FString Deep = FString::ChrN(AshZenoh::MaxJsonDepth + 1, '[') + FString::ChrN(AshZenoh::MaxJsonDepth + 1, ']');
	TestFalse(TEXT("rejects excessive nesting"), Valid(TCHAR_TO_UTF8(*Deep)));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohQueueTest, "AshZenoh.Runtime.BoundedQueue", TestFlags)

bool FAshZenohQueueTest::RunTest(const FString&)
{
	auto Sample = [](int32 Id, int32 Bytes)
	{
		AshZenoh::FSample Result;
		Result.Subscription = Id;
		Result.Payload.SetNumZeroed(Bytes);
		return Result;
	};
	int64 Received = 0, Dropped = 0, Invalid = 0;
	int32 Queued = 0;

	AshZenoh::FInbox ByCount(4, 1024);
	for (int32 Id = 0; Id < 10; ++Id)
	{
		ByCount.Push(Sample(Id, 1));
	}
	ByCount.Counts(Received, Dropped, Invalid, Queued);
	TestEqual(TEXT("received"), Received, 10LL);
	TestEqual(TEXT("dropped by count"), Dropped, 6LL);
	TestEqual(TEXT("queued"), Queued, 4);
	AshZenoh::FSample Out;
	TestTrue(TEXT("pops"), ByCount.Pop(Out));
	TestEqual(TEXT("the oldest samples were dropped"), Out.Subscription, 6);

	AshZenoh::FInbox ByBytes(100, 100);
	ByBytes.Push(Sample(1, 60));
	ByBytes.Push(Sample(2, 60));
	ByBytes.Push(Sample(3, 101));
	ByBytes.Counts(Received, Dropped, Invalid, Queued);
	TestEqual(TEXT("dropped by bytes"), Dropped, 2LL);
	TestEqual(TEXT("one sample kept"), Queued, 1);

	ByBytes.Stop();
	ByBytes.Push(Sample(4, 1));
	TestFalse(TEXT("nothing is delivered after Stop"), ByBytes.Pop(Out));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohTransportTest, "AshZenoh.Runtime.Transport", TestFlags)

bool FAshZenohTransportTest::RunTest(const FString&)
{
	const FString Endpoint = LocalEndpoint();
	FString Error;
	TUniquePtr<AshZenoh::FTransport> Server = AshZenoh::FTransport::Open(Listener(Endpoint), Error);
	TUniquePtr<AshZenoh::FTransport> Client = AshZenoh::FTransport::Open(Dialer(Endpoint), Error);
	if (!TestTrue(TEXT("two peers open: ") + Error, Server.IsValid() && Client.IsValid()))
	{
		return false;
	}

	const TSharedRef<AshZenoh::FInbox> Inbox = MakeShared<AshZenoh::FInbox>(100000, 1 << 26);
	TestTrue(TEXT("subscribes"), Collect(*Client, TEXT("ash/test/**"), Inbox) != 0);
	for (const TCHAR* Bad : { TEXT(""), TEXT("a//b"), TEXT("/a"), TEXT("a/"), TEXT("a?b") })
	{
		TestEqual(FString::Printf(TEXT("subscribe '%s' is rejected"), Bad), Collect(*Client, Bad, Inbox), 0u);
	}
	for (const TCHAR* Bad : { TEXT(""), TEXT("a//b"), TEXT("ash/*"), TEXT("ash/**"), TEXT("a#b") })
	{
		TestFalse(FString::Printf(TEXT("publish '%s' is rejected"), Bad), Put(*Server, Bad, "1"));
	}

	AshZenoh::FSample Out;
	TestTrue(TEXT("sample arrives"), WaitFor([&]() { Put(*Server, TEXT("ash/test/a"), "{\"v\":1}"); return Inbox->Pop(Out); }));
	TestEqual(TEXT("key"), Out.Key, FString(TEXT("ash/test/a")));
	TestEqual(TEXT("encoding"), Out.Encoding, FString(TEXT("application/json")));

	const TSharedRef<AshZenoh::FInbox> Small = MakeShared<AshZenoh::FInbox>(16, 1 << 20);
	TestTrue(TEXT("subscribes with a payload bound"), Collect(*Client, TEXT("ash/burst"), Small, 8) != 0);
	int64 Received = 0, Dropped = 0, Invalid = 0;
	int32 Queued = 0;
	TestTrue(TEXT("oversize payload is dropped"), WaitFor([&]()
	{
		Put(*Server, TEXT("ash/burst"), "\"0123456789\"");
		Small->Counts(Received, Dropped, Invalid, Queued);
		return Dropped > 0;
	}));
	TestEqual(TEXT("oversize payload is not queued"), Queued, 0);
	for (int32 Index = 0; Index < 2000; ++Index)
	{
		Put(*Server, TEXT("ash/burst"), "1");
	}
	WaitFor([&]() { Small->Counts(Received, Dropped, Invalid, Queued); return Dropped > 100; });
	TestEqual(TEXT("a burst stays within the queue bound"), Queued, 16);
	TestTrue(TEXT("a burst counts drops"), Dropped > 100);

	// Publisher restart: the dialing peer reconnects and the subscription keeps working.
	Server.Reset();
	while (Inbox->Pop(Out)) {}
	FPlatformProcess::Sleep(0.5f);
	Server = AshZenoh::FTransport::Open(Listener(Endpoint), Error);
	if (!TestTrue(TEXT("publisher restarts: ") + Error, Server.IsValid()))
	{
		return false;
	}
	TestTrue(TEXT("subscription receives after the restart"),
		WaitFor([&]() { Put(*Server, TEXT("ash/test/again"), "2"); FPlatformProcess::Sleep(0.1f); return Inbox->Pop(Out); }, 15.0));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohLifecycleTest, "AshZenoh.Runtime.Lifecycle", TestFlags)

bool FAshZenohLifecycleTest::RunTest(const FString&)
{
	FString Error;
	FAshZenohSessionConfig Missing = Dialer(TEXT("tcp/127.0.0.1:1"));
	Missing.ConnectTimeoutMs = 500;
	const double Start = FPlatformTime::Seconds();
	TestFalse(TEXT("a missing endpoint fails"), AshZenoh::FTransport::Open(Missing, Error).IsValid());
	const double Took = FPlatformTime::Seconds() - Start;
	TestTrue(FString::Printf(TEXT("and fails within the timeout (%.2f s): %s"), Took, *Error), Took < 3.0 && !Error.IsEmpty());

	Missing.bRequireConnection = false;
	TestTrue(TEXT("an optional connection opens without a peer"), AshZenoh::FTransport::Open(Missing, Error).IsValid());

	TestFalse(TEXT("a malformed endpoint fails"), AshZenoh::FTransport::Open(Dialer(TEXT("nonsense")), Error).IsValid());

	const FString Endpoint = LocalEndpoint();
	const TUniquePtr<AshZenoh::FTransport> Server = AshZenoh::FTransport::Open(Listener(Endpoint), Error);
	for (int32 Cycle = 0; Cycle < 25; ++Cycle)
	{
		TUniquePtr<AshZenoh::FTransport> Client = AshZenoh::FTransport::Open(Dialer(Endpoint), Error);
		if (!TestTrue(FString::Printf(TEXT("cycle %d opens: %s"), Cycle, *Error), Client.IsValid()))
		{
			return false;
		}
		const TSharedRef<AshZenoh::FInbox> Inbox = MakeShared<AshZenoh::FInbox>(8, 1024);
		TestTrue(TEXT("cycle subscribes"), Collect(*Client, TEXT("ash/cycle"), Inbox) != 0);
		// Close while samples are in flight.
		for (int32 Index = 0; Index < 50; ++Index)
		{
			Put(*Server, TEXT("ash/cycle"), "1");
		}
	}
	return true;
}

#endif

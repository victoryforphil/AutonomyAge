#include "AshZenohSubsystem.h"

#include "AshZenohInbox.h"
#include "AshZenohLog.h"
#include "AshZenohTransport.h"
#include "AshZenohValidate.h"
#include "Async/Async.h"
#include "Containers/StringConv.h"
#include "Policies/CondensedJsonPrintPolicy.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"

namespace AshZenoh
{
/** An open or close running on its own thread. The game thread reads the fields after Done is ready. */
struct FSessionOperation
{
	TFuture<void> Done;
	TUniquePtr<FTransport> Transport;
	FString Error;
};
}

namespace
{
FString StateName(EAshZenohSessionState State)
{
	return StaticEnum<EAshZenohSessionState>()->GetNameStringByValue(static_cast<int64>(State));
}
}

UAshZenohSubsystem::UAshZenohSubsystem() = default;
UAshZenohSubsystem::UAshZenohSubsystem(FVTableHelper& Helper) : Super(Helper) {}
UAshZenohSubsystem::~UAshZenohSubsystem() = default;

void UAshZenohSubsystem::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	TickHandle = FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateUObject(this, &UAshZenohSubsystem::Tick));
}

void UAshZenohSubsystem::Deinitialize()
{
	bShuttingDown = true;
	FTSTicker::RemoveTicker(TickHandle);
	// Teardown is synchronous: nothing from this instance may outlive it, and no events fire.
	const int32 ClosedSubscriptions = Subscriptions.Num();
	Subscriptions.Empty();
	OpenWaiters.Empty();
	CloseWaiters.Empty();
	if (Inbox)
	{
		Inbox->Stop();
	}
	if (Operation)
	{
		Operation->Done.Wait();
		Operation->Transport.Reset();
		Operation.Reset();
	}
	const bool bHadSession = State != EAshZenohSessionState::Closed;
	Transport.Reset();
	State = EAshZenohSessionState::Closed;
	if (bHadSession)
	{
		UE_LOG(LogAshZenoh, Log, TEXT("Session closed by game instance shutdown (%d subscriptions released)"), ClosedSubscriptions);
	}
	Super::Deinitialize();
}

void UAshZenohSubsystem::OpenSession(const FAshZenohSessionConfig& Config, FCompletion Completion)
{
	if (bShuttingDown || State != EAshZenohSessionState::Closed)
	{
		const FString Error = bShuttingDown ? FString(TEXT("the game instance is shutting down"))
			: FString::Printf(TEXT("the session is already %s"), *StateName(State));
		ReportError(TEXT("Open Session"), Error);
		if (Completion)
		{
			Completion(false, Error);
		}
		return;
	}

	ActiveConfig = Config;
	bCloseRequested = false;
	Delivered = 0;
	Published = 0;
	InvalidLogged = 0;
	LastMessageSeconds = 0.0;
	LastError.Reset();
	Inbox = MakeShared<AshZenoh::FInbox>(FMath::Max(1, Config.MaxQueuedMessages), FMath::Max(1, Config.MaxQueuedBytes));
	if (Completion)
	{
		OpenWaiters.Add(MoveTemp(Completion));
	}

	Operation = MakeShared<AshZenoh::FSessionOperation>();
	Operation->Done = Async(EAsyncExecution::Thread, [Pending = Operation.Get(), Config]()
	{
		Pending->Transport = AshZenoh::FTransport::Open(Config, Pending->Error);
	});
	SetState(EAshZenohSessionState::Opening);
}

void UAshZenohSubsystem::CloseSession(FCompletion Completion)
{
	if (State == EAshZenohSessionState::Closed)
	{
		if (Completion)
		{
			Completion(true, FString());
		}
		return;
	}
	if (Completion)
	{
		CloseWaiters.Add(MoveTemp(Completion));
	}
	if (State == EAshZenohSessionState::Closing)
	{
		return;
	}

	Subscriptions.Empty();
	Inbox->Stop();
	if (State == EAshZenohSessionState::Opening)
	{
		bCloseRequested = true;
		return;
	}
	StartClose(MoveTemp(Transport));
}

void UAshZenohSubsystem::StartClose(TUniquePtr<AshZenoh::FTransport> Closing)
{
	Operation = MakeShared<AshZenoh::FSessionOperation>();
	Operation->Transport = MoveTemp(Closing);
	Operation->Done = Async(EAsyncExecution::Thread, [Pending = Operation.Get()]()
	{
		Pending->Transport.Reset();
	});
	SetState(EAshZenohSessionState::Closing);
}

void UAshZenohSubsystem::FinishOperation()
{
	const TSharedPtr<AshZenoh::FSessionOperation> Finished = MoveTemp(Operation);
	Operation.Reset();

	if (State == EAshZenohSessionState::Closing)
	{
		SetState(EAshZenohSessionState::Closed);
		Complete(CloseWaiters, true, FString());
		return;
	}

	TArray<FCompletion> Waiting = MoveTemp(OpenWaiters);
	OpenWaiters.Reset();
	if (bCloseRequested)
	{
		const FString Cancelled = TEXT("cancelled by Close Session");
		if (Finished->Transport)
		{
			StartClose(MoveTemp(Finished->Transport));
		}
		else
		{
			SetState(EAshZenohSessionState::Closed, Cancelled);
			Complete(CloseWaiters, true, FString());
		}
		Complete(Waiting, false, Cancelled);
		return;
	}

	if (!Finished->Transport)
	{
		SetState(EAshZenohSessionState::Closed, Finished->Error);
		ReportError(TEXT("Open Session"), Finished->Error);
		Complete(Waiting, false, Finished->Error);
		return;
	}

	Transport = MoveTemp(Finished->Transport);
	SetState(EAshZenohSessionState::Open);
	Complete(Waiting, true, FString());
}

void UAshZenohSubsystem::Complete(TArray<FCompletion>& Waiters, bool bSuccess, const FString& Error)
{
	// A completion may call back into Open or Close, so detach the list first.
	TArray<FCompletion> Ready = MoveTemp(Waiters);
	Waiters.Reset();
	for (FCompletion& Waiter : Ready)
	{
		Waiter(bSuccess, Error);
	}
}

bool UAshZenohSubsystem::Subscribe(const FString& KeyExpression, FAshZenohMessageDelegate OnMessage,
	FAshZenohSubscriptionHandle& Handle, FString& Error)
{
	Handle = FAshZenohSubscriptionHandle();
	Error.Reset();
	if (State != EAshZenohSessionState::Open)
	{
		Error = TEXT("the session is not open");
	}
	else if (!OnMessage.IsBound())
	{
		Error = TEXT("On Message is not bound to an event");
	}
	else
	{
		const int32 Id = NextSubscriptionId++;
		const TSharedPtr<AshZenoh::FInbox> Target = Inbox;
		const uint32 TransportId = Transport->Subscribe(KeyExpression, ActiveConfig.MaxPayloadBytes,
			[Target, Id](FString&& Key, FString&& Encoding, TArray<uint8>&& Payload)
			{
				AshZenoh::FSample Sample;
				Sample.Subscription = Id;
				Sample.ReceivedAt = FDateTime::Now();
				Sample.Key = MoveTemp(Key);
				Sample.Encoding = MoveTemp(Encoding);
				// Validate here to keep parsing work for rejected samples off the game thread.
				if (AshZenoh::ValidateJson(Payload, Sample.Error))
				{
					Sample.Payload = MoveTemp(Payload);
				}
				Target->Push(MoveTemp(Sample));
			},
			[Target]() { Target->Reject(); }, Error);
		if (TransportId != 0)
		{
			Subscriptions.Add(Id, FSubscription{ TransportId, KeyExpression, OnMessage });
			Handle.Id = Id;
			UE_LOG(LogAshZenoh, Log, TEXT("Subscribed to %s"), *KeyExpression);
			return true;
		}
	}
	ReportError(TEXT("Subscribe"), Error);
	return false;
}

bool UAshZenohSubsystem::Unsubscribe(FAshZenohSubscriptionHandle Handle)
{
	FSubscription Removed;
	if (!Subscriptions.RemoveAndCopyValue(Handle.Id, Removed))
	{
		return false;
	}
	Transport->Unsubscribe(Removed.TransportId);
	return true;
}

bool UAshZenohSubsystem::PublishJson(const FString& Key, const FJsonObjectWrapper& JsonObject, FString& Error)
{
	FString Json;
	const TSharedRef<TJsonWriter<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>> Writer =
		TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Json);
	if (!JsonObject.JsonObject.IsValid() || !FJsonSerializer::Serialize(JsonObject.JsonObject.ToSharedRef(), Writer))
	{
		Error = TEXT("could not serialize the JSON object");
		ReportError(TEXT("Publish JSON"), Error);
		return false;
	}
	return PublishJsonString(Key, Json, Error);
}

bool UAshZenohSubsystem::PublishJsonString(const FString& Key, const FString& Json, FString& Error)
{
	Error.Reset();
	const FTCHARToUTF8 Utf8(*Json, Json.Len());
	const TConstArrayView<uint8> Bytes(reinterpret_cast<const uint8*>(Utf8.Get()), Utf8.Length());
	if (State != EAshZenohSessionState::Open)
	{
		Error = TEXT("the session is not open");
	}
	// Non-finite numbers serialize as nan or inf and are rejected here.
	else if (AshZenoh::ValidateJson(Bytes, Error) && Transport->PutJson(Key, Bytes, Error))
	{
		++Published;
		return true;
	}
	ReportError(TEXT("Publish JSON"), Error);
	return false;
}

FAshZenohStats UAshZenohSubsystem::GetStats() const
{
	FAshZenohStats Stats;
	if (Inbox)
	{
		Inbox->Counts(Stats.Received, Stats.Dropped, Stats.Invalid, Stats.Queued);
	}
	Stats.Delivered = Delivered;
	Stats.Published = Published;
	Stats.Subscriptions = Subscriptions.Num();
	return Stats;
}

TArray<FString> UAshZenohSubsystem::GetSubscriptionKeys() const
{
	TArray<FString> Keys;
	for (const TPair<int32, FSubscription>& Pair : Subscriptions)
	{
		Keys.Add(Pair.Value.KeyExpression);
	}
	return Keys;
}

double UAshZenohSubsystem::GetLastMessageAge() const
{
	return LastMessageSeconds > 0.0 ? FPlatformTime::Seconds() - LastMessageSeconds : -1.0;
}

bool UAshZenohSubsystem::Tick(float DeltaSeconds)
{
	if (Operation && Operation->Done.IsReady())
	{
		FinishOperation();
	}
	DrainInbox();
	return true;
}

void UAshZenohSubsystem::DrainInbox()
{
	const TSharedPtr<AshZenoh::FInbox> Source = Inbox;
	AshZenoh::FSample Sample;
	// Pop returns false once an event handler closes the session.
	for (int32 Count = 0; Source && Count < FMath::Max(1, ActiveConfig.MaxMessagesPerFrame) && Source->Pop(Sample); ++Count)
	{
		const FSubscription* Subscription = Subscriptions.Find(Sample.Subscription);
		if (!Subscription)
		{
			continue;
		}
		if (!Sample.Error.IsEmpty())
		{
			const FString Error = FString::Printf(TEXT("rejected sample on '%s': %s"), *Sample.Key, *Sample.Error);
			if (++InvalidLogged <= 5 || InvalidLogged % 100 == 0)
			{
				UE_LOG(LogAshZenoh, Warning, TEXT("Receive: %s (%lld rejected)"), *Error, InvalidLogged);
			}
			LastError = FString::Printf(TEXT("Receive: %s"), *Error);
			OnError.Broadcast(TEXT("Receive"), Error);
			continue;
		}

		FAshZenohMessage Message;
		Message.Key = MoveTemp(Sample.Key);
		Message.Encoding = MoveTemp(Sample.Encoding);
		Message.Subscription.Id = Sample.Subscription;
		Message.ReceivedAt = Sample.ReceivedAt;
		const FUTF8ToTCHAR Text(reinterpret_cast<const ANSICHAR*>(Sample.Payload.GetData()), Sample.Payload.Num());
		Message.Json = FString::ConstructFromPtrSize(Text.Get(), Text.Length());
		if (Delivered++ == 0)
		{
			UE_LOG(LogAshZenoh, Log, TEXT("First message received on %s"), *Message.Key);
		}
		LastMessageSeconds = FPlatformTime::Seconds();
		// Handlers may change the subscription map, so call a copy.
		const FAshZenohMessageDelegate Delegate = Subscription->Delegate;
		OnMessageDelivered.Broadcast(Message);
		Delegate.ExecuteIfBound(Message);
	}
}

void UAshZenohSubsystem::SetState(EAshZenohSessionState NewState, const FString& Detail)
{
	State = NewState;
	UE_LOG(LogAshZenoh, Log, TEXT("Session %s%s%s"), *StateName(NewState), Detail.IsEmpty() ? TEXT("") : TEXT(": "), *Detail);
	OnSessionStateChanged.Broadcast(NewState, Detail);
}

void UAshZenohSubsystem::ReportError(const FString& FailedOperation, const FString& Error)
{
	UE_LOG(LogAshZenoh, Warning, TEXT("%s: %s"), *FailedOperation, *Error);
	LastError = FString::Printf(TEXT("%s: %s"), *FailedOperation, *Error);
	OnError.Broadcast(FailedOperation, Error);
}

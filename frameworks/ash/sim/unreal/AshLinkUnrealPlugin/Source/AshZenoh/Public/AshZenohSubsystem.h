#pragma once

#include "AshZenohTypes.h"
#include "Containers/Ticker.h"
#include "CoreMinimal.h"
#include "JsonObjectWrapper.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "AshZenohSubsystem.generated.h"

namespace AshZenoh
{
class FInbox;
class FTransport;
struct FSessionOperation;
}

/**
 * Owns one Zenoh session per game instance. All functions and events run on the game thread.
 * Open and close run on worker threads; use the Open/Close Zenoh Session nodes to await them.
 */
UCLASS()
class ASHZENOH_API UAshZenohSubsystem : public UGameInstanceSubsystem
{
	GENERATED_BODY()

public:
	using FCompletion = TFunction<void(bool bSuccess, const FString& Error)>;

	UAshZenohSubsystem();
	UAshZenohSubsystem(FVTableHelper& Helper);
	virtual ~UAshZenohSubsystem() override;

	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;

	void OpenSession(const FAshZenohSessionConfig& Config, FCompletion Completion);
	void CloseSession(FCompletion Completion);

	UFUNCTION(BlueprintPure, Category = "Ash|Zenoh")
	EAshZenohSessionState GetSessionState() const { return State; }

	/** Subscribe to a key expression such as ash/mavlink/&#42;/&#42;/HEARTBEAT. The session must be open. */
	UFUNCTION(BlueprintCallable, Category = "Ash|Zenoh", meta = (ReturnDisplayName = "Success"))
	bool Subscribe(const FString& KeyExpression, UPARAM(DisplayName = "On Message") FAshZenohMessageDelegate OnMessage,
		FAshZenohSubscriptionHandle& Handle, FString& Error);

	UFUNCTION(BlueprintCallable, Category = "Ash|Zenoh", meta = (ReturnDisplayName = "Success"))
	bool Unsubscribe(FAshZenohSubscriptionHandle Handle);

	/** Publish an object as compact UTF-8 JSON with encoding application/json. */
	UFUNCTION(BlueprintCallable, Category = "Ash|Zenoh", meta = (DisplayName = "Publish JSON", ReturnDisplayName = "Success"))
	bool PublishJson(const FString& Key, const FJsonObjectWrapper& JsonObject, FString& Error);

	/** Publish any JSON text after validating it. */
	UFUNCTION(BlueprintCallable, Category = "Ash|Zenoh", meta = (DisplayName = "Publish JSON String", ReturnDisplayName = "Success"))
	bool PublishJsonString(const FString& Key, const FString& Json, FString& Error);

	UFUNCTION(BlueprintPure, Category = "Ash|Zenoh")
	FAshZenohStats GetStats() const;

	// Read-only hooks for native tooling such as the diagnostics overlay.
	const FAshZenohSessionConfig& GetSessionConfig() const { return ActiveConfig; }
	TArray<FString> GetSubscriptionKeys() const;
	/** The most recent operation error or rejected sample since the session was opened. */
	const FString& GetLastError() const { return LastError; }
	/** Seconds since the last delivered message, or a negative value if there has been none. */
	double GetLastMessageAge() const;
	/** Fires for every delivered message, before the subscription's own event. */
	TMulticastDelegate<void(const FAshZenohMessage&)> OnMessageDelivered;

	UPROPERTY(BlueprintAssignable, Category = "Ash|Zenoh")
	FAshZenohStateEvent OnSessionStateChanged;

	/** Operation errors and rejected incoming samples. */
	UPROPERTY(BlueprintAssignable, Category = "Ash|Zenoh")
	FAshZenohErrorEvent OnError;

private:
	bool Tick(float DeltaSeconds);
	void FinishOperation();
	void StartClose(TUniquePtr<AshZenoh::FTransport> Closing);
	void DrainInbox();
	void SetState(EAshZenohSessionState NewState, const FString& Detail = FString());
	void ReportError(const FString& Operation, const FString& Error);
	static void Complete(TArray<FCompletion>& Waiters, bool bSuccess, const FString& Error);

	struct FSubscription
	{
		uint32 TransportId = 0;
		FString KeyExpression;
		FAshZenohMessageDelegate Delegate;
	};

	EAshZenohSessionState State = EAshZenohSessionState::Closed;
	bool bCloseRequested = false;
	bool bShuttingDown = false;
	FAshZenohSessionConfig ActiveConfig;
	TUniquePtr<AshZenoh::FTransport> Transport;
	TSharedPtr<AshZenoh::FSessionOperation> Operation;
	TSharedPtr<AshZenoh::FInbox> Inbox;
	TMap<int32, FSubscription> Subscriptions;
	TArray<FCompletion> OpenWaiters;
	TArray<FCompletion> CloseWaiters;
	int32 NextSubscriptionId = 1;
	int64 Delivered = 0;
	int64 Published = 0;
	int64 InvalidLogged = 0;
	double LastMessageSeconds = 0.0;
	FString LastError;
	FTSTicker::FDelegateHandle TickHandle;
};

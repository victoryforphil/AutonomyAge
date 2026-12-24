#pragma once

#include "AshZenohTypes.h"
#include "CoreMinimal.h"
#include "Kismet/BlueprintAsyncActionBase.h"
#include "AshZenohAsyncActions.generated.h"

class UAshZenohSubsystem;

DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FAshZenohSessionResult, const FString&, Error);

UCLASS()
class ASHZENOH_API UAshZenohOpenSessionAction : public UBlueprintAsyncActionBase
{
	GENERATED_BODY()

public:
	UFUNCTION(BlueprintCallable, Category = "Ash|Zenoh",
		meta = (DisplayName = "Open Zenoh Session", BlueprintInternalUseOnly = "true", WorldContext = "WorldContextObject", AutoCreateRefTerm = "Config"))
	static UAshZenohOpenSessionAction* OpenZenohSession(UObject* WorldContextObject, const FAshZenohSessionConfig& Config);

	UPROPERTY(BlueprintAssignable)
	FAshZenohSessionResult Opened;

	UPROPERTY(BlueprintAssignable)
	FAshZenohSessionResult Failed;

	virtual void Activate() override;

private:
	TWeakObjectPtr<UAshZenohSubsystem> Subsystem;
	FAshZenohSessionConfig Config;
};

UCLASS()
class ASHZENOH_API UAshZenohCloseSessionAction : public UBlueprintAsyncActionBase
{
	GENERATED_BODY()

public:
	UFUNCTION(BlueprintCallable, Category = "Ash|Zenoh",
		meta = (DisplayName = "Close Zenoh Session", BlueprintInternalUseOnly = "true", WorldContext = "WorldContextObject"))
	static UAshZenohCloseSessionAction* CloseZenohSession(UObject* WorldContextObject);

	UPROPERTY(BlueprintAssignable)
	FAshZenohSessionResult Closed;

	UPROPERTY(BlueprintAssignable)
	FAshZenohSessionResult Failed;

	virtual void Activate() override;

private:
	TWeakObjectPtr<UAshZenohSubsystem> Subsystem;
};

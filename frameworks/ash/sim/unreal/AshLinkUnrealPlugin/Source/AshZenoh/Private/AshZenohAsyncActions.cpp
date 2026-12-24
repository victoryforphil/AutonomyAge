#include "AshZenohAsyncActions.h"

#include "AshZenohSubsystem.h"
#include "Engine/Engine.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"

namespace
{
UAshZenohSubsystem* FindSubsystem(UObject* WorldContextObject)
{
	const UWorld* World = GEngine ? GEngine->GetWorldFromContextObject(WorldContextObject, EGetWorldErrorMode::LogAndReturnNull) : nullptr;
	const UGameInstance* Instance = World ? World->GetGameInstance() : nullptr;
	return Instance ? Instance->GetSubsystem<UAshZenohSubsystem>() : nullptr;
}

const TCHAR* NoSubsystem = TEXT("no game instance is available");
}

UAshZenohOpenSessionAction* UAshZenohOpenSessionAction::OpenZenohSession(UObject* WorldContextObject, const FAshZenohSessionConfig& Config)
{
	UAshZenohOpenSessionAction* Action = NewObject<UAshZenohOpenSessionAction>();
	Action->Subsystem = FindSubsystem(WorldContextObject);
	Action->Config = Config;
	Action->RegisterWithGameInstance(WorldContextObject);
	return Action;
}

void UAshZenohOpenSessionAction::Activate()
{
	if (!Subsystem.IsValid())
	{
		Failed.Broadcast(NoSubsystem);
		SetReadyToDestroy();
		return;
	}
	Subsystem->OpenSession(Config, [WeakThis = TWeakObjectPtr<UAshZenohOpenSessionAction>(this)](bool bSuccess, const FString& Error)
	{
		if (UAshZenohOpenSessionAction* Action = WeakThis.Get())
		{
			(bSuccess ? Action->Opened : Action->Failed).Broadcast(Error);
			Action->SetReadyToDestroy();
		}
	});
}

UAshZenohCloseSessionAction* UAshZenohCloseSessionAction::CloseZenohSession(UObject* WorldContextObject)
{
	UAshZenohCloseSessionAction* Action = NewObject<UAshZenohCloseSessionAction>();
	Action->Subsystem = FindSubsystem(WorldContextObject);
	Action->RegisterWithGameInstance(WorldContextObject);
	return Action;
}

void UAshZenohCloseSessionAction::Activate()
{
	if (!Subsystem.IsValid())
	{
		Failed.Broadcast(NoSubsystem);
		SetReadyToDestroy();
		return;
	}
	Subsystem->CloseSession([WeakThis = TWeakObjectPtr<UAshZenohCloseSessionAction>(this)](bool bSuccess, const FString& Error)
	{
		if (UAshZenohCloseSessionAction* Action = WeakThis.Get())
		{
			(bSuccess ? Action->Closed : Action->Failed).Broadcast(Error);
			Action->SetReadyToDestroy();
		}
	});
}

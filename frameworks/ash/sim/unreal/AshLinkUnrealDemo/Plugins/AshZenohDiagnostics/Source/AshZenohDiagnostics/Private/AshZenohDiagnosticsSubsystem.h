#pragma once

#include "AshZenohTypes.h"
#include "Containers/Deque.h"
#include "CoreMinimal.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "AshZenohDiagnosticsSubsystem.generated.h"

class UAshZenohSubsystem;

/**
 * Draws the message log and status panels for this game instance's Zenoh subsystem.
 * Console: AshZenoh.Diagnostics 0|1, or AshZenoh.ToggleDiagnostics.
 */
UCLASS()
class UAshZenohDiagnosticsSubsystem : public UGameInstanceSubsystem
{
	GENERATED_BODY()

public:
	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;

private:
	struct FEntry
	{
		int64 Number = 0;
		FString Time;
		FString Key;
		FString Encoding;
		FString Preview;
		FString Json;
		int32 JsonLength = 0;
	};

	void Record(const FAshZenohMessage& Message);
	void Draw();
	void DrawMessages();
	void DrawStatus(const UAshZenohSubsystem& Zenoh);
	void SampleRates(const UAshZenohSubsystem& Zenoh);

	TDeque<FEntry> History;
	int64 NextNumber = 1;
	int64 SelectedNumber = 0;
	int64 SkippedWhilePaused = 0;
	bool bPaused = false;
	char Filter[128] = {};

	double RateTime = 0.0;
	FAshZenohStats RateBase;
	float ReceiveRate = 0.0f;
	float PublishRate = 0.0f;

	FDelegateHandle DrawHandle;
	FDelegateHandle MessageHandle;
};

#pragma once

#include "Commandlets/Commandlet.h"
#include "CoreMinimal.h"
#include "AshZenohDemoCommandlet.generated.h"

/**
 * Regenerates the demo Blueprint and level in the plugin's Content folder:
 *   UnrealEditor-Cmd AshSim.uproject -run=AshZenohDemo -unattended -nullrhi
 */
UCLASS()
class UAshZenohDemoCommandlet : public UCommandlet
{
	GENERATED_BODY()

public:
	virtual int32 Main(const FString& Params) override;
};

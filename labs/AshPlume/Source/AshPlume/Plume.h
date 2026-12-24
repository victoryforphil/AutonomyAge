#pragma once
#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "GameFramework/HUD.h"
#include "Plume.generated.h"

UCLASS()
class APlumeMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    APlumeMode();
};

UCLASS()
class APlumeHUD : public AHUD
{
    GENERATED_BODY()
public:
    virtual void DrawHUD() override;
    virtual void BeginPlay() override;
private:
    UPROPERTY(Transient)
    TObjectPtr<class UTextureRenderTarget2D> Surface;
    float Time = 12, Growth = .76f, Wind = .64f, Yaw = -.16f, Elevation = .15f, Range = 1.f;
    bool Reel = false, Frozen = false, Info = true, AutoGrow = false;
    int32 Steps = 96, CaptureFrame = 0;
};

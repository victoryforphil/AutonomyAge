#include "Plume.h"
#include "Engine/Canvas.h"
#include "Engine/Engine.h"
#include "Engine/TextureRenderTarget2D.h"
#include "GameFramework/PlayerController.h"
#include "GlobalShader.h"
#include "PixelShaderUtils.h"
#include "RenderGraphUtils.h"
#include "ShaderParameterStruct.h"
#include "UnrealClient.h"

IMPLEMENT_PRIMARY_GAME_MODULE(FDefaultGameModuleImpl, AshPlume, "AshPlume");

class FPlumePS : public FGlobalShader
{
    DECLARE_GLOBAL_SHADER(FPlumePS);
    SHADER_USE_PARAMETER_STRUCT(FPlumePS, FGlobalShader);
    BEGIN_SHADER_PARAMETER_STRUCT(FParameters, )
        SHADER_PARAMETER(FVector4f, Weather)
        SHADER_PARAMETER(FVector4f, Orbit)
        SHADER_PARAMETER(FVector2f, Resolution)
        RENDER_TARGET_BINDING_SLOTS()
    END_SHADER_PARAMETER_STRUCT()
};
IMPLEMENT_GLOBAL_SHADER(FPlumePS, "/Project/Plume.usf", "MainPS", SF_Pixel);

APlumeMode::APlumeMode()
{
    HUDClass = APlumeHUD::StaticClass();
    DefaultPawnClass = nullptr;
}

void APlumeHUD::BeginPlay()
{
    Super::BeginPlay();
    const TCHAR* Args = FCommandLine::Get();
    FParse::Value(Args, TEXT("Growth="), Growth);
    FParse::Value(Args, TEXT("Wind="), Wind);
    FParse::Value(Args, TEXT("OrbitYaw="), Yaw);
    FParse::Value(Args, TEXT("Elevation="), Elevation);
    FParse::Value(Args, TEXT("Range="), Range);
    FParse::Value(Args, TEXT("PlumeSteps="), Steps);
    Frozen = FParse::Value(Args, TEXT("PlumeTime="), Time);
    Info = !FParse::Param(Args, TEXT("Clean"));
    Reel = FParse::Param(Args, TEXT("Reel"));
    CaptureFrame = Reel || FParse::Param(Args, TEXT("CapturePlume")) ? 1 : 0;
}

void APlumeHUD::DrawHUD()
{
    Super::DrawHUD();
    if (!Canvas || !PlayerOwner || Canvas->SizeX < 1 || Canvas->SizeY < 1) return;
    const auto Press = [this](FKey Key){ return PlayerOwner->WasInputKeyJustPressed(Key); };
    const auto Axis = [this](FKey Pos, FKey Neg){
        return float(PlayerOwner->IsInputKeyDown(Pos)) - float(PlayerOwner->IsInputKeyDown(Neg));
    };
    const float Dt = FMath::Min(GetWorld()->GetDeltaSeconds(), .1f);
    if (Press(EKeys::SpaceBar)) Frozen = !Frozen;
    if (Press(EKeys::H)) Info = !Info;
    if (Press(EKeys::G)) AutoGrow = !AutoGrow;
    if (Press(EKeys::Q)) Steps = Steps >= 144 ? 48 : Steps + 48;
    if (Press(EKeys::One)) { Growth = .03f; Wind = .18f; Range = .16f; }
    if (Press(EKeys::Two)) { Growth = .4f; Wind = .45f; Range = .63f; }
    if (Press(EKeys::Three)) { Growth = 1; Wind = 1; Range = 1.35f; }
    if (Press(EKeys::Four)) { Growth = 1; Wind = .09f; Range = 1.15f; }
    if (!Frozen) Time += Dt;
    Growth = FMath::Clamp(Growth + Dt * (.25f * Axis(EKeys::Up,EKeys::Down) + (AutoGrow && !Frozen ? .035f : 0.f)), .01f, 1.f);
    Wind = FMath::Clamp(Wind + Dt * .45f * Axis(EKeys::Right,EKeys::Left), -1.f, 1.f);
    Yaw += Dt * Axis(EKeys::D,EKeys::A);
    Elevation = FMath::Clamp(Elevation + Dt * Axis(EKeys::W,EKeys::S), .02f, 1.54f);
    Range = FMath::Clamp(Range * FMath::Exp(Dt * Axis(EKeys::X,EKeys::Z)), .04f, 5.f);
    Steps = FMath::Clamp(Steps, 32, 256);

    if (Reel)
    {
        const float U = FMath::Clamp((CaptureFrame - 17) / 239.f, 0.f, 1.f);
        const float Ramp = FMath::SmoothStep(0.f, .75f, U);
        Time = 10.f + U * 10.f;
        Growth = .045f + .955f * Ramp;
        Wind = .28f + .54f * Ramp;
        Yaw = -.4f + U * .68f;
        Elevation = .31f - U * .2f;
        Range = .24f + Ramp * .98f;
        Info = false;
    }

    const FIntPoint Size(Canvas->SizeX, Canvas->SizeY);
    if (!Surface || Surface->SizeX != Size.X || Surface->SizeY != Size.Y)
    {
        Surface = NewObject<UTextureRenderTarget2D>(this);
        Surface->InitCustomFormat(Size.X, Size.Y, PF_FloatRGBA, true);
        Surface->UpdateResourceImmediate(true);
    }
    auto* Target = Surface->GameThread_GetRenderTargetResource();
    const FVector4f Weather(Time,Growth,Wind,float(Steps));
    const FVector4f Orbit(Yaw,Elevation,Range,0);
    ENQUEUE_RENDER_COMMAND(AshPlumePass)([Target,Size,Weather,Orbit](FRHICommandListImmediate& Cmd){
        FRDGBuilder Graph(Cmd);
        auto* Output = Graph.RegisterExternalTexture(CreateRenderTarget(Target->GetRenderTargetTexture(), TEXT("AshOutput")));
        auto* Params = Graph.AllocParameters<FPlumePS::FParameters>();
        Params->Weather = Weather;
        Params->Orbit = Orbit;
        Params->Resolution = FVector2f(Size.X,Size.Y);
        Params->RenderTargets[0] = FRenderTargetBinding(Output, ERenderTargetLoadAction::ENoAction);
        auto* Map = GetGlobalShaderMap(GMaxRHIFeatureLevel);
        TShaderMapRef<FPlumePS> Shader(Map);
        FPixelShaderUtils::AddFullscreenPass(Graph, Map, RDG_EVENT_NAME("AshPlume"), Shader, Params, FIntRect(FIntPoint::ZeroValue,Size));
        Graph.Execute();
    });
    DrawTexture(Surface,0,0,Size.X,Size.Y,0,0,1,1,FLinearColor::White,BLEND_Opaque);
    if (Info)
    {
        DrawRect(FLinearColor(0.01f,.015f,.02f,.78f),18,18,520,65);
        DrawText(FString::Printf(TEXT("ASH    /    Growth %.0f%%     Wind %+.2f     %d steps    %s"),Growth*100,Wind,Steps,Frozen?TEXT("Paused"):AutoGrow?TEXT("Growing"):TEXT("Live")),FLinearColor::White,30,25,GEngine->GetMediumFont(),1.1f);
        DrawText(TEXT("1-4 presets    WASD orbit    ZX zoom    Arrows growth / wind    G grow    Space pause    Q quality    H hide"),FLinearColor::White,30,54,GEngine->GetSmallFont());
    }
    if (Reel)
    {
        if (CaptureFrame >= 17 && CaptureFrame < 257)
            FScreenshotRequest::RequestScreenshot(FString::Printf(TEXT("Ash%04d.png"),CaptureFrame-17),false,false);
        if (++CaptureFrame > 263) FPlatformMisc::RequestExit(false);
        return;
    }
    if (CaptureFrame && ++CaptureFrame == 18)
        FScreenshotRequest::RequestScreenshot(TEXT("Plume.png"),false,false);
    if (CaptureFrame > 28 && !FScreenshotRequest::IsScreenshotRequested())
        FPlatformMisc::RequestExit(false);
}

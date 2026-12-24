#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "HAL/IConsoleManager.h"
#include "Misc/App.h"
#include "Misc/AutomationTest.h"
#include "Misc/CommandLine.h"
#include "Misc/Paths.h"
#include "Tests/AutomationCommon.h"
#include "UnrealClient.h"
#include "Widgets/SViewport.h"

#if WITH_DEV_AUTOMATION_TESTS

// For a running game (packaged Development or -game) on the demo level with telemetry arriving.
// -AshZenohShots=<dir> receives the screenshots. Needs a renderer, such as -RenderOffscreen.
namespace
{
void Do(TFunction<void()> Run)
{
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([Run]()
	{
		Run();
		return true;
	}));
}

void Wait(float Seconds)
{
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(Seconds));
}

void Press(const FKey& Key)
{
	Do([Key]()
	{
		FSlateApplication& Slate = FSlateApplication::Get();
		Slate.SetAllUserFocusToGameViewport();
		const FKeyEvent Event(Key, FModifierKeysState(), 0, false, 0, 0);
		Slate.ProcessKeyDownEvent(Event);
		Slate.ProcessKeyUpEvent(Event);
	});
	Wait(0.5f);
}

/** Clicks a point in ImGui canvas coordinates, spreading move, press and release over frames. */
void Click(const FVector2D& Point)
{
	const TSharedRef<int32> Frame = MakeShared<int32>(0);
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([Point, Frame]()
	{
		const FVector2D At = GEngine->GameViewport->GetGameViewportWidget()->GetCachedGeometry().GetAbsolutePosition() + Point;
		FSlateApplication& Slate = FSlateApplication::Get();
		const bool bDown = *Frame == 3;
		const TSet<FKey> Pressed = bDown ? TSet<FKey>{ EKeys::LeftMouseButton } : TSet<FKey>();
		const FPointerEvent Event(0, At, At, Pressed, bDown || *Frame == 6 ? EKeys::LeftMouseButton : EKeys::Invalid,
			0.0f, FModifierKeysState());
		if (*Frame < 2)
		{
			Slate.ProcessMouseMoveEvent(Event);
		}
		else if (*Frame == 3)
		{
			Slate.ProcessMouseButtonDownEvent(nullptr, Event);
		}
		else if (*Frame == 6)
		{
			Slate.ProcessMouseButtonUpEvent(Event);
		}
		return ++*Frame > 9;
	}));
}

void Screenshot(const FString& File)
{
	Do([File]() { FScreenshotRequest::RequestScreenshot(File, true, false); });
	Wait(1.5f);
}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohOverlayGameTest, "AshZenoh.Diagnostics.Overlay",
	EAutomationTestFlags::ClientContext | EAutomationTestFlags::ProductFilter)

bool FAshZenohOverlayGameTest::RunTest(const FString&)
{
	IConsoleVariable* Show = IConsoleManager::Get().FindConsoleVariable(TEXT("AshZenoh.Diagnostics"));
	if (!TestNotNull(TEXT("diagnostics module is loaded"), Show) || !TestTrue(TEXT("a renderer is available"), FApp::CanEverRender()))
	{
		return false;
	}
	FString Directory = FPaths::ProjectSavedDir() / TEXT("Screenshots/AshZenoh");
	FParse::Value(FCommandLine::Get(), TEXT("AshZenohShots="), Directory);

	Wait(3.0f);
	Press(EKeys::F7);
	Do([this, Show]() { TestEqual(TEXT("F7 shows the panels"), Show->GetInt(), 1); });
	Wait(4.0f);
	Screenshot(Directory / TEXT("game-overlay-1-shown.png"));
	Press(EKeys::F6);
	// The second row of the messages panel at its default position.
	Click(FVector2D(760, 212));
	Screenshot(Directory / TEXT("game-overlay-2-selected.png"));
	Press(EKeys::F6);
	Press(EKeys::F7);
	Do([this, Show]() { TestEqual(TEXT("F7 hides the panels"), Show->GetInt(), 0); });
	return true;
}

#endif

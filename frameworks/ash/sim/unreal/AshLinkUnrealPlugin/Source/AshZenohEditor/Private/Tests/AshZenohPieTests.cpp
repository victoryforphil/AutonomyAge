#include "AshZenohSubsystem.h"
#include "Editor.h"
#include "Engine/GameInstance.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "Widgets/SViewport.h"
#include "Engine/World.h"
#include "HAL/IConsoleManager.h"
#include "Misc/AutomationTest.h"
#include "Misc/CommandLine.h"
#include "Misc/Paths.h"
#include "Tests/AutomationCommon.h"
#include "Tests/AutomationEditorCommon.h"
#include "UnrealClient.h"

#if WITH_DEV_AUTOMATION_TESTS

// Play In Editor checks against the demo level. They expect a Zenoh listener on tcp/127.0.0.1:7447
// (QuadLink, or labs/ashsim-zenoh/receiver.py --connect "" --listen tcp/127.0.0.1:7447).
namespace
{
constexpr EAutomationTestFlags PieFlags = EAutomationTestFlags::EditorContext | EAutomationTestFlags::ProductFilter;
const TCHAR* DemoMap = TEXT("/AshZenoh/Demo/L_AshZenohDemo");

UAshZenohSubsystem* PlaySubsystem()
{
	const UWorld* World = GEditor ? GEditor->PlayWorld.Get() : nullptr;
	const UGameInstance* Instance = World ? World->GetGameInstance() : nullptr;
	return Instance ? Instance->GetSubsystem<UAshZenohSubsystem>() : nullptr;
}

/** Queues a step that repeats each frame until it returns true or times out. */
void Step(FAutomationTestBase* Test, const FString& What, double Timeout, TFunction<bool()> Run)
{
	const TSharedRef<double> Started = MakeShared<double>(0.0);
	ADD_LATENT_AUTOMATION_COMMAND(FFunctionLatentCommand([Test, What, Timeout, Run, Started]()
	{
		if (*Started == 0.0)
		{
			*Started = FPlatformTime::Seconds();
		}
		if (Run())
		{
			Test->AddInfo(FString::Printf(TEXT("%s (%.2f s)"), *What, FPlatformTime::Seconds() - *Started));
			return true;
		}
		if (FPlatformTime::Seconds() - *Started > Timeout)
		{
			Test->AddError(FString::Printf(TEXT("timed out: %s"), *What));
			return true;
		}
		return false;
	}));
}

bool LoadDemo(FAutomationTestBase* Test)
{
	FAutomationEditorCommonUtils::LoadMap(DemoMap);
	const UWorld* World = GEditor->GetEditorWorldContext().World();
	return Test->TestEqual(TEXT("demo level loaded"), World ? World->GetOutermost()->GetName() : FString(), FString(DemoMap));
}

void StartPlay(FAutomationTestBase* Test)
{
	ADD_LATENT_AUTOMATION_COMMAND(FStartPIECommand(false));
	Step(Test, TEXT("demo Blueprint opened a session with two subscriptions"), 30.0, []()
	{
		const UAshZenohSubsystem* Zenoh = PlaySubsystem();
		return Zenoh && Zenoh->GetSessionState() == EAshZenohSessionState::Open && Zenoh->GetStats().Subscriptions == 2
			&& Zenoh->GetStats().Published >= 1;
	});
}

void StopPlay(FAutomationTestBase* Test)
{
	ADD_LATENT_AUTOMATION_COMMAND(FEndPlayMapCommand());
	Step(Test, TEXT("play stopped"), 30.0, []() { return !GEditor->PlayWorld; });
}
}

void Screenshot(FAutomationTestBase* Test, const FString& Directory, const FString& Name)
{
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(0.5f));
	const FString File = Directory / Name + TEXT(".png");
	Step(Test, FString::Printf(TEXT("screenshot %s"), *File), 5.0, [Test, File]()
	{
		FScreenshotRequest::RequestScreenshot(File, true, false);
		const FAshZenohStats Stats = PlaySubsystem()->GetStats();
		Test->AddInfo(FString::Printf(TEXT("received=%lld delivered=%lld published=%lld dropped=%lld"),
			Stats.Received, Stats.Delivered, Stats.Published, Stats.Dropped));
		return true;
	});
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(1.0f));
}

void PressKey(FAutomationTestBase* Test, const FKey& Key)
{
	Step(Test, FString::Printf(TEXT("press %s"), *Key.ToString()), 5.0, [Key]()
	{
		FSlateApplication& Slate = FSlateApplication::Get();
		Slate.SetAllUserFocusToGameViewport();
		const FKeyEvent Event(Key, FModifierKeysState(), 0, false, 0, 0);
		Slate.ProcessKeyDownEvent(Event);
		Slate.ProcessKeyUpEvent(Event);
		return true;
	});
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(0.5f));
}

/** Clicks a point given in ImGui canvas coordinates, which start at the game viewport's corner. */
void Click(FAutomationTestBase* Test, const FVector2D& Point)
{
	const TSharedRef<int32> Frame = MakeShared<int32>(0);
	Step(Test, FString::Printf(TEXT("click %.0f,%.0f"), Point.X, Point.Y), 5.0, [Point, Frame]()
	{
		// ImGui needs the move, press and release on separate frames.
		const TSharedPtr<SViewport> Viewport = GEditor->PlayWorld->GetGameViewport()->GetGameViewportWidget();
		const FVector2D At = Viewport->GetCachedGeometry().GetAbsolutePosition() + Point;
		FSlateApplication& Slate = FSlateApplication::Get();
		const bool bDown = *Frame == 3;
		const TSet<FKey> Pressed = bDown ? TSet<FKey>{ EKeys::LeftMouseButton } : TSet<FKey>();
		const FPointerEvent Event(0, At, At, Pressed, bDown || *Frame == 6 ? EKeys::LeftMouseButton : EKeys::Invalid,
			0.0f, FModifierKeysState());
		if (*Frame == 0 || *Frame == 1)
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
	});
}

void Type(FAutomationTestBase* Test, const FString& Text)
{
	Step(Test, FString::Printf(TEXT("type %s"), *Text), 5.0, [Text]()
	{
		for (const TCHAR Character : Text)
		{
			FSlateApplication::Get().ProcessKeyCharEvent(FCharacterEvent(Character, FModifierKeysState(), 0, false));
		}
		return true;
	});
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohPieLifecycleTest, "AshZenoh.PIE.Lifecycle", PieFlags)

bool FAshZenohPieLifecycleTest::RunTest(const FString&)
{
	// These operations are rejected on purpose.
	AddExpectedError(TEXT("Publish JSON:"), EAutomationExpectedErrorFlags::Contains, 0);
	AddExpectedError(TEXT("Subscribe:"), EAutomationExpectedErrorFlags::Contains, 0);
	AddExpectedError(TEXT("Open Session:"), EAutomationExpectedErrorFlags::Contains, 0);

	if (!LoadDemo(this))
	{
		return false;
	}

	for (int32 Cycle = 1; Cycle <= 5; ++Cycle)
	{
		StartPlay(this);
		if (FParse::Param(FCommandLine::Get(), TEXT("AshZenohRequireData")))
		{
			Step(this, TEXT("a message was delivered to the Blueprint"), 30.0, []()
			{
				return PlaySubsystem() && PlaySubsystem()->GetStats().Delivered > 0;
			});
		}
		if (Cycle == 1)
		{
			Step(this, TEXT("invalid publishes and subscriptions return errors"), 1.0, [this]()
			{
				UAshZenohSubsystem* Zenoh = PlaySubsystem();
				FString Error;
				TestFalse(TEXT("wildcard publish key"), Zenoh->PublishJsonString(TEXT("ash/*"), TEXT("{}"), Error));
				TestFalse(TEXT("empty chunk in publish key"), Zenoh->PublishJsonString(TEXT("ash//x"), TEXT("{}"), Error));
				TestFalse(TEXT("malformed outgoing text"), Zenoh->PublishJsonString(TEXT("ash/sim/demo"), TEXT("{oops"), Error));
				FJsonObjectWrapper NotFinite;
				NotFinite.JsonObject->SetNumberField(TEXT("v"), std::numeric_limits<double>::quiet_NaN());
				TestFalse(TEXT("non-finite number"), Zenoh->PublishJson(TEXT("ash/sim/demo"), NotFinite, Error));
				FAshZenohSubscriptionHandle Handle;
				TestFalse(TEXT("unbound event"), Zenoh->Subscribe(TEXT("ash/x"), FAshZenohMessageDelegate(), Handle, Error));
				TestEqual(TEXT("failed subscriptions get no handle"), Handle.Id, 0);
				TestFalse(TEXT("unsubscribing an unknown handle"), Zenoh->Unsubscribe(Handle));
				return true;
			});

			// Close, fail to open a missing endpoint, cancel an open, then reopen.
			const TSharedRef<TArray<FString>> Results = MakeShared<TArray<FString>>();
			auto Record = [Results](const TCHAR* Name)
			{
				return [Results, Name](bool bSuccess, const FString& Error)
				{
					Results->Add(FString::Printf(TEXT("%s:%d"), Name, bSuccess ? 1 : 0));
				};
			};
			FAshZenohSessionConfig Missing;
			Missing.ConnectEndpoints = { TEXT("tcp/127.0.0.1:1") };
			Missing.ConnectTimeoutMs = 1500;
			Step(this, TEXT("close requested"), 1.0, [Record]() { PlaySubsystem()->CloseSession(Record(TEXT("close"))); return true; });
			Step(this, TEXT("closed"), 10.0, [Results]() { return Results->Contains(TEXT("close:1")); });
			Step(this, TEXT("open of a missing endpoint requested"), 1.0, [Record, Missing]()
			{
				PlaySubsystem()->OpenSession(Missing, Record(TEXT("missing")));
				return PlaySubsystem()->GetSessionState() == EAshZenohSessionState::Opening;
			});
			Step(this, TEXT("missing endpoint reported"), 10.0, [Results]() { return Results->Contains(TEXT("missing:0")); });
			Step(this, TEXT("open then close immediately"), 1.0, [Record, Missing]()
			{
				PlaySubsystem()->OpenSession(Missing, Record(TEXT("cancelled")));
				PlaySubsystem()->CloseSession(Record(TEXT("cancel-close")));
				return true;
			});
			Step(this, TEXT("cancelled open settled"), 10.0, [Results]()
			{
				return Results->Contains(TEXT("cancelled:0")) && Results->Contains(TEXT("cancel-close:1"))
					&& PlaySubsystem()->GetSessionState() == EAshZenohSessionState::Closed;
			});
			Step(this, TEXT("reopen requested"), 1.0, [Record]()
			{
				PlaySubsystem()->OpenSession(FAshZenohSessionConfig(), Record(TEXT("reopen")));
				return true;
			});
			Step(this, TEXT("reopened"), 10.0, [Results]() { return Results->Contains(TEXT("reopen:1")); });
		}
		StopPlay(this);
	}

	// Stop play while an open is still in flight.
	StartPlay(this);
	Step(this, TEXT("start a slow open and leave it running"), 10.0, []()
	{
		UAshZenohSubsystem* Zenoh = PlaySubsystem();
		if (Zenoh->GetSessionState() == EAshZenohSessionState::Open)
		{
			Zenoh->CloseSession(nullptr);
			return false;
		}
		if (Zenoh->GetSessionState() != EAshZenohSessionState::Closed)
		{
			return false;
		}
		FAshZenohSessionConfig Missing;
		Missing.ConnectEndpoints = { TEXT("tcp/127.0.0.1:1") };
		Zenoh->OpenSession(Missing, nullptr);
		return true;
	});
	StopPlay(this);
	StartPlay(this);
	StopPlay(this);
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FAshZenohPieOverlayTest, "AshZenoh.PIE.Overlay", PieFlags)

bool FAshZenohPieOverlayTest::RunTest(const FString&)
{
	// Needs a renderer. -AshZenohShots=<dir> receives screenshots of the panels and each control.
	FString Directory = FPaths::ProjectSavedDir() / TEXT("Screenshots/AshZenoh");
	FParse::Value(FCommandLine::Get(), TEXT("AshZenohShots="), Directory);

	if (!LoadDemo(this))
	{
		return false;
	}
	IConsoleVariable* Show = IConsoleManager::Get().FindConsoleVariable(TEXT("AshZenoh.Diagnostics"));
	if (!TestNotNull(TEXT("diagnostics module is loaded"), Show))
	{
		return false;
	}
	Show->Set(0, ECVF_SetByConsole);
	auto Expect = [this, Show](int32 Value, const TCHAR* What)
	{
		Step(this, What, 2.0, [Show, Value]() { return Show->GetInt() == Value; });
	};

	StartPlay(this);
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(3.0f));
	Screenshot(this, Directory, TEXT("overlay-0-hidden"));
	PressKey(this, EKeys::F7);
	Expect(1, TEXT("F7 shows the panels"));
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(5.0f));
	Screenshot(this, Directory, TEXT("overlay-1-shown"));
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(5.0f));
	Screenshot(this, Directory, TEXT("overlay-2-updated"));

	// Positions follow the panels' default layout.
	const FVector2D Messages(460, 120);
	PressKey(this, EKeys::F6);
	Click(this, Messages + FVector2D(300, 92));
	Screenshot(this, Directory, TEXT("overlay-3-selected"));
	Click(this, Messages + FVector2D(284, 35));
	ADD_LATENT_AUTOMATION_COMMAND(FWaitLatentCommand(4.0f));
	Screenshot(this, Directory, TEXT("overlay-4-paused"));
	Click(this, Messages + FVector2D(130, 35));
	Type(this, TEXT("mavlink"));
	Screenshot(this, Directory, TEXT("overlay-5-filtered"));
	Click(this, Messages + FVector2D(363, 35));
	Screenshot(this, Directory, TEXT("overlay-6-cleared"));
	PressKey(this, EKeys::F6);
	PressKey(this, EKeys::F7);
	Expect(0, TEXT("F7 hides the panels"));
	StopPlay(this);
	return true;
}

#endif

#include "AshZenohDiagnosticsSubsystem.h"

#include "AshZenohSubsystem.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"
#include "HAL/IConsoleManager.h"
#include "ImGuiDelegates.h"
#include "ImGuiModule.h"

#include <imgui.h>

namespace
{
/** History bounds: the newest entries, each keeping at most this much of its payload. */
constexpr int32 MaxEntries = 200;
constexpr int32 MaxStoredJson = 8 * 1024;
constexpr int32 PreviewLength = 120;

TAutoConsoleVariable<int32> CVarDiagnostics(
	TEXT("AshZenoh.Diagnostics"), 0, TEXT("Show the AshZenoh ImGui panels (F7 by default)."));

FAutoConsoleCommand ToggleCommand(
	TEXT("AshZenoh.ToggleDiagnostics"), TEXT("Show or hide the AshZenoh ImGui panels."),
	FConsoleCommandDelegate::CreateLambda([]()
	{
		const bool bShow = CVarDiagnostics.GetValueOnGameThread() == 0;
		CVarDiagnostics->Set(bShow ? 1 : 0, ECVF_SetByConsole);
		// Release the mouse and keyboard when the panels are hidden.
		if (!bShow)
		{
			if (FImGuiModule* ImGuiModule = FModuleManager::GetModulePtr<FImGuiModule>("ImGui"))
			{
				ImGuiModule->GetProperties().SetInputEnabled(false);
			}
		}
	}));

void Text(const FString& Value)
{
	ImGui::TextUnformatted(TCHAR_TO_UTF8(*Value));
}

void Row(const char* Label, const FString& Value)
{
	ImGui::TableNextRow();
	ImGui::TableNextColumn();
	ImGui::TextUnformatted(Label);
	ImGui::TableNextColumn();
	ImGui::TextWrapped("%s", TCHAR_TO_UTF8(*Value));
}
}

void UAshZenohDiagnosticsSubsystem::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	UAshZenohSubsystem* Zenoh = Collection.InitializeDependency<UAshZenohSubsystem>();
	MessageHandle = Zenoh->OnMessageDelivered.AddUObject(this, &UAshZenohDiagnosticsSubsystem::Record);
	// Multi-context delegates run for every world, so Draw filters to this instance's world.
	DrawHandle = FImGuiDelegates::OnMultiContextDebug().AddUObject(this, &UAshZenohDiagnosticsSubsystem::Draw);
}

void UAshZenohDiagnosticsSubsystem::Deinitialize()
{
	FImGuiDelegates::OnMultiContextDebug().Remove(DrawHandle);
	if (UAshZenohSubsystem* Zenoh = GetGameInstance()->GetSubsystem<UAshZenohSubsystem>())
	{
		Zenoh->OnMessageDelivered.Remove(MessageHandle);
	}
	Super::Deinitialize();
}

void UAshZenohDiagnosticsSubsystem::Record(const FAshZenohMessage& Message)
{
	if (bPaused)
	{
		++SkippedWhilePaused;
		return;
	}
	FEntry Entry;
	Entry.Number = NextNumber++;
	Entry.Time = Message.ReceivedAt.ToString(TEXT("%H:%M:%S.%s"));
	Entry.Key = Message.Key;
	Entry.Encoding = Message.Encoding;
	Entry.Preview = Message.Json.Left(PreviewLength).Replace(TEXT("\n"), TEXT(" "));
	Entry.Json = Message.Json.Left(MaxStoredJson);
	Entry.JsonLength = Message.Json.Len();
	History.PushLast(MoveTemp(Entry));
	while (History.Num() > MaxEntries)
	{
		History.PopFirst();
	}
}

void UAshZenohDiagnosticsSubsystem::SampleRates(const UAshZenohSubsystem& Zenoh)
{
	const double Now = FPlatformTime::Seconds();
	const double Elapsed = Now - RateTime;
	if (Elapsed < 1.0)
	{
		return;
	}
	const FAshZenohStats Stats = Zenoh.GetStats();
	// Counters restart with each session.
	ReceiveRate = static_cast<float>(FMath::Max<int64>(0, Stats.Received - RateBase.Received) / Elapsed);
	PublishRate = static_cast<float>(FMath::Max<int64>(0, Stats.Published - RateBase.Published) / Elapsed);
	RateBase = Stats;
	RateTime = Now;
}

void UAshZenohDiagnosticsSubsystem::Draw()
{
	const UAshZenohSubsystem* Zenoh = GetGameInstance()->GetSubsystem<UAshZenohSubsystem>();
	if (!Zenoh || GWorld != GetGameInstance()->GetWorld())
	{
		return;
	}
	SampleRates(*Zenoh);
	if (CVarDiagnostics.GetValueOnGameThread() == 0)
	{
		return;
	}
	DrawStatus(*Zenoh);
	DrawMessages();
}

void UAshZenohDiagnosticsSubsystem::DrawStatus(const UAshZenohSubsystem& Zenoh)
{
	ImGui::SetNextWindowPos(ImVec2(16, 120), ImGuiCond_FirstUseEver);
	ImGui::SetNextWindowSize(ImVec2(430, 370), ImGuiCond_FirstUseEver);
	if (ImGui::Begin("Ash Zenoh - stats and status") && ImGui::BeginTable("status", 2, ImGuiTableFlags_RowBg))
	{
		ImGui::TableSetupColumn("name", ImGuiTableColumnFlags_WidthFixed, 130.0f);
		ImGui::TableSetupColumn("value", ImGuiTableColumnFlags_WidthStretch);

		const FAshZenohStats Stats = Zenoh.GetStats();
		const FAshZenohSessionConfig& Config = Zenoh.GetSessionConfig();
		const double Age = Zenoh.GetLastMessageAge();
		const TArray<FString> Keys = Zenoh.GetSubscriptionKeys();

		Row("Session", StaticEnum<EAshZenohSessionState>()->GetNameStringByValue(static_cast<int64>(Zenoh.GetSessionState())));
		Row("Connect", FString::Join(Config.ConnectEndpoints, TEXT(", ")));
		Row("Listen", FString::Join(Config.ListenEndpoints, TEXT(", ")));
		Row("Subscriptions", Keys.IsEmpty() ? FString(TEXT("none")) : FString::Join(Keys, TEXT("\n")));
		Row("Last message", Age < 0 ? FString(TEXT("none")) : FString::Printf(TEXT("%.1f s ago"), Age));
		Row("RX total", FString::Printf(TEXT("%lld received, %lld delivered"), Stats.Received, Stats.Delivered));
		Row("RX rate", FString::Printf(TEXT("%.1f msg/s"), ReceiveRate));
		Row("TX total", FString::Printf(TEXT("%lld published"), Stats.Published));
		Row("TX rate", FString::Printf(TEXT("%.1f msg/s"), PublishRate));
		Row("Queued", FString::FromInt(Stats.Queued));
		Row("Dropped", FString::Printf(TEXT("%lld"), Stats.Dropped));
		Row("Rejected", FString::Printf(TEXT("%lld"), Stats.Invalid));
		Row("Last error", Zenoh.GetLastError().IsEmpty() ? FString(TEXT("none")) : Zenoh.GetLastError());
		ImGui::EndTable();
	}
	ImGui::End();
}

void UAshZenohDiagnosticsSubsystem::DrawMessages()
{
	ImGui::SetNextWindowPos(ImVec2(460, 120), ImGuiCond_FirstUseEver);
	ImGui::SetNextWindowSize(ImVec2(780, 520), ImGuiCond_FirstUseEver);
	if (!ImGui::Begin("Ash Zenoh - incoming messages"))
	{
		ImGui::End();
		return;
	}

	ImGui::SetNextItemWidth(260);
	ImGui::InputTextWithHint("##filter", "filter by key", Filter, sizeof(Filter));
	ImGui::SameLine();
	ImGui::Checkbox("Pause", &bPaused);
	ImGui::SameLine();
	if (ImGui::Button("Clear"))
	{
		History.Empty();
		SelectedNumber = 0;
		SkippedWhilePaused = 0;
	}
	ImGui::SameLine();
	ImGui::Text("%d of %d kept, %lld skipped while paused", History.Num(), MaxEntries, static_cast<long long>(SkippedWhilePaused));

	const FString Wanted = UTF8_TO_TCHAR(Filter);
	TArray<const FEntry*> Shown;
	const FEntry* Selected = nullptr;
	for (int32 Index = History.Num() - 1; Index >= 0; --Index)
	{
		const FEntry& Entry = History[Index];
		if (Wanted.IsEmpty() || Entry.Key.Contains(Wanted))
		{
			Shown.Add(&Entry);
		}
		if (Entry.Number == SelectedNumber)
		{
			Selected = &Entry;
		}
	}

	const float ListHeight = ImGui::GetContentRegionAvail().y * 0.6f;
	if (ImGui::BeginTable("messages", 4, ImGuiTableFlags_ScrollY | ImGuiTableFlags_RowBg | ImGuiTableFlags_Resizable, ImVec2(0, ListHeight)))
	{
		ImGui::TableSetupScrollFreeze(0, 1);
		ImGui::TableSetupColumn("Arrived", ImGuiTableColumnFlags_WidthFixed, 100.0f);
		ImGui::TableSetupColumn("Key", ImGuiTableColumnFlags_WidthStretch, 2.0f);
		ImGui::TableSetupColumn("Encoding", ImGuiTableColumnFlags_WidthFixed, 110.0f);
		ImGui::TableSetupColumn("Payload", ImGuiTableColumnFlags_WidthStretch, 3.0f);
		ImGui::TableHeadersRow();

		ImGuiListClipper Clipper;
		Clipper.Begin(Shown.Num());
		while (Clipper.Step())
		{
			for (int32 Index = Clipper.DisplayStart; Index < Clipper.DisplayEnd; ++Index)
			{
				const FEntry& Entry = *Shown[Index];
				ImGui::TableNextRow();
				ImGui::TableNextColumn();
				ImGui::PushID(static_cast<int>(Entry.Number));
				if (ImGui::Selectable(TCHAR_TO_UTF8(*Entry.Time), Entry.Number == SelectedNumber, ImGuiSelectableFlags_SpanAllColumns))
				{
					SelectedNumber = Entry.Number;
				}
				ImGui::PopID();
				ImGui::TableNextColumn();
				Text(Entry.Key);
				ImGui::TableNextColumn();
				Text(Entry.Encoding);
				ImGui::TableNextColumn();
				Text(Entry.Preview);
			}
		}
		ImGui::EndTable();
	}

	ImGui::SeparatorText("Selected message");
	if (ImGui::BeginChild("detail"))
	{
		if (Selected)
		{
			Text(Selected->Key);
			if (Selected->JsonLength > Selected->Json.Len())
			{
				ImGui::Text("showing %d of %d characters", Selected->Json.Len(), Selected->JsonLength);
			}
			ImGui::TextWrapped("%s", TCHAR_TO_UTF8(*Selected->Json));
		}
		else
		{
			ImGui::TextDisabled("Select a row to inspect its JSON.");
		}
	}
	ImGui::EndChild();
	ImGui::End();
}

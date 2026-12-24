using UnrealBuildTool;

public class AshZenohDiagnostics : ModuleRules
{
	public AshZenohDiagnostics(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

		PrivateDependencyModuleNames.AddRange(new string[] { "Core", "CoreUObject", "Engine", "InputCore", "Slate", "SlateCore", "AshZenoh", "ImGui" });
	}
}

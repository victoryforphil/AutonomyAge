using UnrealBuildTool;

public class AshZenohEditor : ModuleRules
{
	public AshZenohEditor(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

		PrivateDependencyModuleNames.AddRange(new string[] {
			"Core", "CoreUObject", "Engine", "UnrealEd", "BlueprintGraph", "InputCore", "Slate", "SlateCore",
			"Json", "JsonUtilities", "JsonBlueprintUtilities", "AshZenoh",
		});
	}
}

using UnrealBuildTool;

public class AshZenoh : ModuleRules
{
	public AshZenoh(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

		PublicDependencyModuleNames.AddRange(new string[] { "Core", "CoreUObject", "Engine", "JsonUtilities" });
		PrivateDependencyModuleNames.AddRange(new string[] { "Json", "ZenohC" });
	}
}

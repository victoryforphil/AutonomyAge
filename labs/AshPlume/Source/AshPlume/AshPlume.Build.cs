using UnrealBuildTool;

public class AshPlume : ModuleRules
{
    public AshPlume(ReadOnlyTargetRules target) : base(target)
    {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "InputCore", "RenderCore", "RHI", "Renderer" });
    }
}

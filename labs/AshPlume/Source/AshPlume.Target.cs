using UnrealBuildTool;

public class AshPlumeTarget : TargetRules
{
    public AshPlumeTarget(TargetInfo target) : base(target)
    {
        Type = TargetType.Game;
        DefaultBuildSettings = BuildSettingsVersion.V7;
        IncludeOrderVersion = EngineIncludeOrderVersion.Unreal5_8;
        ExtraModuleNames.Add("AshPlume");
    }
}

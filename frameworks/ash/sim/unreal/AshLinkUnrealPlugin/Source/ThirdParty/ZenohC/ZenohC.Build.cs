using System.IO;
using UnrealBuildTool;

public class ZenohC : ModuleRules
{
	public ZenohC(ReadOnlyTargetRules Target) : base(Target)
	{
		Type = ModuleType.External;

		if (Target.Platform != UnrealTargetPlatform.Linux)
		{
			throw new BuildException("AshZenoh currently provisions zenoh-c for Linux x86-64 only.");
		}

		string Library = Path.Combine(ModuleDirectory, "lib", "Linux", "libzenohc.so");
		if (!File.Exists(Library))
		{
			throw new BuildException("Missing {0}. Run sim/unreal/demo.py deploy, or the plugin's Scripts/provision_zenoh_c.sh, first.", Library);
		}

		PublicSystemIncludePaths.Add(Path.Combine(ModuleDirectory, "include"));
		PublicAdditionalLibraries.Add(Library);
		// Copy next to the module binary, where its $ORIGIN rpath finds it in editor and packaged builds.
		RuntimeDependencies.Add("$(BinaryOutputDir)/libzenohc.so", Library);
	}
}

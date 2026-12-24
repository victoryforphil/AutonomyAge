# Vendored UnrealImGui

This directory is a copy of the Unreal integration for Dear ImGui, without Git metadata.

- Integration: https://github.com/segross/UnrealImGui (MIT, `LICENSE`)
- Revision: `5b091a1b242197ad884c3ab29b810cd2ff8b2cf5`, the head of pull request 73, "Update Dear ImGui to 1.92.9b and support UE 5.8". The pull request is open and unmerged. https://github.com/segross/UnrealImGui/pull/73
- Dear ImGui: `v1.92.9b`, commit `f1cc2ae15e53a861a874c3034aae6798fde194ab` (MIT, `Source/ThirdParty/ImGuiLibrary/LICENSE.txt`). The copied upstream files were compared byte for byte with that tag.
- Copied: `ImGui.uplugin`, `LICENSE`, `README.md`, `CHANGES.md`, `Resources/`, `Source/`. Left out: `Docs/`, `Scripts/`, `Tests/`, `.gitignore`.
- Local changes: one, in `Source/ImGui/Private/ImGuiModuleManager.cpp`. `FImGuiModuleManager::Tick` does nothing while `GIsInitialLoad` is set. Without this, a cooked Linux game with a renderer asserted at startup (`PixelFormatEnum`, `Texture.cpp`), because the pre-load screen ticks Slate before `EPixelFormat` is registered. Re-apply it on update.

The pull request reports verification on Windows only. Linux results for AshSim are in `docs/ashsim-zenoh-verification.note.md`.

To update, fetch the new revision elsewhere, replace these paths, and update this file.

#pragma once

#include "Containers/ArrayView.h"
#include "Containers/UnrealString.h"

namespace AshZenoh
{
inline constexpr int32 MaxJsonDepth = 128;

/**
 * Strict RFC 8259 check of UTF-8 bytes. Unreal's reader accepts some malformed input and
 * replaces invalid UTF-8, so samples are checked before they reach Blueprints or the wire.
 */
bool ValidateJson(TConstArrayView<uint8> Utf8, FString& OutError);
}

#pragma once

#include "CoreMinimal.h"
#include "JsonObjectWrapper.h"
#include "Kismet/BlueprintFunctionLibrary.h"
#include "AshZenohJsonLibrary.generated.h"

/**
 * Small additions to Epic's Json Blueprint Utilities. A path is a dot-separated list of
 * field names and array indices, for example "payload.fields.type" or "items.0.name".
 * The Try Get functions return false for a missing field, JSON null or a different type.
 */
UCLASS()
class ASHZENOH_API UAshZenohJsonLibrary : public UBlueprintFunctionLibrary
{
	GENERATED_BODY()

public:
	/** Not pure: every execution creates one new object. */
	UFUNCTION(BlueprintCallable, Category = "Ash|Json")
	static FJsonObjectWrapper MakeEmptyJsonObject();

	UFUNCTION(BlueprintPure, Category = "Ash|Json", meta = (ReturnDisplayName = "Success"))
	static bool TryGetJsonObject(const FJsonObjectWrapper& JsonObject, const FString& Path, FJsonObjectWrapper& Value);

	UFUNCTION(BlueprintPure, Category = "Ash|Json", meta = (ReturnDisplayName = "Success"))
	static bool TryGetJsonString(const FJsonObjectWrapper& JsonObject, const FString& Path, FString& Value);

	UFUNCTION(BlueprintPure, Category = "Ash|Json", meta = (ReturnDisplayName = "Success"))
	static bool TryGetJsonNumber(const FJsonObjectWrapper& JsonObject, const FString& Path, double& Value);

	UFUNCTION(BlueprintPure, Category = "Ash|Json", meta = (ReturnDisplayName = "Success"))
	static bool TryGetJsonBool(const FJsonObjectWrapper& JsonObject, const FString& Path, bool& Value);

	/** True only when the path exists and holds JSON null. */
	UFUNCTION(BlueprintPure, Category = "Ash|Json")
	static bool IsJsonNull(const FJsonObjectWrapper& JsonObject, const FString& Path);

	/** Set a top-level field to JSON null. */
	UFUNCTION(BlueprintCallable, Category = "Ash|Json")
	static void SetJsonNull(const FJsonObjectWrapper& JsonObject, const FString& FieldName);
};

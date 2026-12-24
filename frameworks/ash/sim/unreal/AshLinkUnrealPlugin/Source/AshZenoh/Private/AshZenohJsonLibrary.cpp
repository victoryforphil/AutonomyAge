#include "AshZenohJsonLibrary.h"

#include "Dom/JsonObject.h"
#include "Dom/JsonValue.h"
#include "Policies/CondensedJsonPrintPolicy.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"

namespace
{
TSharedPtr<FJsonValue> Resolve(const FJsonObjectWrapper& Root, const FString& Path)
{
	TArray<FString> Parts;
	Path.ParseIntoArray(Parts, TEXT("."), false);
	if (!Root.JsonObject.IsValid() || Parts.IsEmpty())
	{
		return nullptr;
	}

	TSharedPtr<FJsonValue> Value = Root.JsonObject->TryGetField(Parts[0]);
	for (int32 Index = 1; Index < Parts.Num() && Value.IsValid(); ++Index)
	{
		const FString& Part = Parts[Index];
		if (Value->Type == EJson::Object)
		{
			Value = Value->AsObject()->TryGetField(Part);
		}
		else if (Value->Type == EJson::Array && !Part.IsEmpty() && Part.IsNumeric()
			&& Value->AsArray().IsValidIndex(FCString::Atoi(*Part)))
		{
			Value = Value->AsArray()[FCString::Atoi(*Part)];
		}
		else
		{
			return nullptr;
		}
	}
	return Value;
}
}

FJsonObjectWrapper UAshZenohJsonLibrary::MakeEmptyJsonObject()
{
	FJsonObjectWrapper Result;
	Result.JsonString = TEXT("{}");
	return Result;
}

bool UAshZenohJsonLibrary::TryGetJsonObject(const FJsonObjectWrapper& JsonObject, const FString& Path, FJsonObjectWrapper& Value)
{
	const TSharedPtr<FJsonValue> Found = Resolve(JsonObject, Path);
	Value = FJsonObjectWrapper();
	if (!Found.IsValid() || Found->Type != EJson::Object)
	{
		return false;
	}
	Value.JsonObject = Found->AsObject();
	Value.JsonObjectToString(Value.JsonString);
	return true;
}

bool UAshZenohJsonLibrary::TryGetJsonString(const FJsonObjectWrapper& JsonObject, const FString& Path, FString& Value)
{
	const TSharedPtr<FJsonValue> Found = Resolve(JsonObject, Path);
	const bool bFound = Found.IsValid() && Found->Type == EJson::String;
	Value = bFound ? Found->AsString() : FString();
	return bFound;
}

bool UAshZenohJsonLibrary::TryGetJsonNumber(const FJsonObjectWrapper& JsonObject, const FString& Path, double& Value)
{
	const TSharedPtr<FJsonValue> Found = Resolve(JsonObject, Path);
	const bool bFound = Found.IsValid() && Found->Type == EJson::Number;
	Value = bFound ? Found->AsNumber() : 0.0;
	return bFound;
}

bool UAshZenohJsonLibrary::TryGetJsonBool(const FJsonObjectWrapper& JsonObject, const FString& Path, bool& Value)
{
	const TSharedPtr<FJsonValue> Found = Resolve(JsonObject, Path);
	const bool bFound = Found.IsValid() && Found->Type == EJson::Boolean;
	Value = bFound && Found->AsBool();
	return bFound;
}

bool UAshZenohJsonLibrary::IsJsonNull(const FJsonObjectWrapper& JsonObject, const FString& Path)
{
	const TSharedPtr<FJsonValue> Found = Resolve(JsonObject, Path);
	return Found.IsValid() && Found->Type == EJson::Null;
}

void UAshZenohJsonLibrary::SetJsonNull(const FJsonObjectWrapper& JsonObject, const FString& FieldName)
{
	if (JsonObject.JsonObject.IsValid())
	{
		JsonObject.JsonObject->SetField(FieldName, MakeShared<FJsonValueNull>());
	}
}

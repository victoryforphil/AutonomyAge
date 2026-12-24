#include "AshZenohDemoCommandlet.h"

#include "AshZenohAsyncActions.h"
#include "AshZenohJsonLibrary.h"
#include "AshZenohSubsystem.h"
#include "Components/StaticMeshComponent.h"
#include "Components/TextRenderComponent.h"
#include "EdGraph/EdGraph.h"
#include "EdGraphSchema_K2.h"
#include "Engine/Blueprint.h"
#include "Engine/BlueprintGeneratedClass.h"
#include "Engine/DirectionalLight.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/TextRenderActor.h"
#include "Engine/World.h"
#include "FileHelpers.h"
#include "GameFramework/PlayerStart.h"
#include "HAL/FileManager.h"
#include "JsonBlueprintFunctionLibrary.h"
#include "K2Node_AddDelegate.h"
#include "K2Node_AsyncAction.h"
#include "K2Node_BreakStruct.h"
#include "K2Node_CallArrayFunction.h"
#include "K2Node_CallFunction.h"
#include "K2Node_CustomEvent.h"
#include "K2Node_Event.h"
#include "K2Node_GetSubsystem.h"
#include "K2Node_IfThenElse.h"
#include "Kismet/KismetArrayLibrary.h"
#include "Kismet/KismetMathLibrary.h"
#include "Kismet/KismetStringLibrary.h"
#include "Kismet/KismetSystemLibrary.h"
#include "Kismet2/BlueprintEditorUtils.h"
#include "Kismet2/KismetEditorUtilities.h"
#include "Misc/PackageName.h"
#include "UObject/SavePackage.h"

DEFINE_LOG_CATEGORY_STATIC(LogAshZenohDemo, Log, All);

namespace
{
const TCHAR* BlueprintPackage = TEXT("/AshZenoh/Demo/BP_AshZenohDemo");
const TCHAR* MapPackage = TEXT("/AshZenoh/Demo/L_AshZenohDemo");
const TCHAR* MavlinkKey = TEXT("ash/mavlink/**");
const TCHAR* InboundKey = TEXT("ash/sim/in");
const TCHAR* OutboundKey = TEXT("ash/sim/demo");

/** Places and wires K2 nodes the way the Blueprint editor would, failing loudly on a bad connection. */
class FGraphBuilder
{
public:
	explicit FGraphBuilder(UEdGraph* InGraph) : Graph(InGraph), Schema(GetDefault<UEdGraphSchema_K2>()) {}

	bool bFailed = false;

	template <typename T>
	T* Node(int32 X, int32 Y, TFunctionRef<void(T&)> Configure = [](T&) {})
	{
		T* Result = NewObject<T>(Graph);
		Graph->AddNode(Result, false, false);
		Result->CreateNewGuid();
		Configure(*Result);
		Result->PostPlacedNewNode();
		Result->AllocateDefaultPins();
		Result->NodePosX = X;
		Result->NodePosY = Y;
		return Result;
	}

	UK2Node_CallFunction* Call(int32 X, int32 Y, UClass* Owner, FName Function)
	{
		UFunction* Target = Owner->FindFunctionByName(Function);
		check(Target);
		return Node<UK2Node_CallFunction>(X, Y, [Target](UK2Node_CallFunction& N) { N.SetFromFunction(Target); });
	}

	/** Epic's wildcard Get Field / Set Field nodes, which live in a private graph module. */
	UK2Node_CallFunction* JsonFieldNode(int32 X, int32 Y, const TCHAR* ClassName, const FString& Field)
	{
		UClass* Class = FindObject<UClass>(nullptr, *FString::Printf(TEXT("/Script/JsonBlueprintGraph.%s"), ClassName));
		check(Class);
		UK2Node_CallFunction* Result = NewObject<UK2Node_CallFunction>(Graph, Class);
		Graph->AddNode(Result, false, false);
		Result->CreateNewGuid();
		Result->PostPlacedNewNode();
		Result->AllocateDefaultPins();
		Result->NodePosX = X;
		Result->NodePosY = Y;
		Default(Result, TEXT("FieldName"), Field);
		return Result;
	}

	UEdGraphPin* Pin(UEdGraphNode* Owner, FName Name)
	{
		UEdGraphPin* Result = Owner->FindPin(Name);
		if (!Result)
		{
			TArray<FString> Names;
			for (const UEdGraphPin* Candidate : Owner->Pins)
			{
				Names.Add(Candidate->PinName.ToString());
			}
			UE_LOG(LogAshZenohDemo, Error, TEXT("No pin %s on %s; pins: %s"), *Name.ToString(), *Owner->GetName(), *FString::Join(Names, TEXT(", ")));
			bFailed = true;
		}
		return Result;
	}

	void Link(UEdGraphNode* From, FName FromPin, UEdGraphNode* To, FName ToPin)
	{
		UEdGraphPin* Output = Pin(From, FromPin);
		UEdGraphPin* Input = Pin(To, ToPin);
		if (Output && Input && !Schema->TryCreateConnection(Output, Input))
		{
			UE_LOG(LogAshZenohDemo, Error, TEXT("Cannot connect %s.%s to %s.%s"), *From->GetName(), *FromPin.ToString(), *To->GetName(), *ToPin.ToString());
			bFailed = true;
		}
	}

	void Then(UEdGraphNode* From, UEdGraphNode* To) { Link(From, TEXT("then"), To, TEXT("execute")); }

	void Default(UEdGraphNode* Owner, FName Name, const FString& Value)
	{
		if (UEdGraphPin* Target = Pin(Owner, Name))
		{
			Schema->TrySetDefaultValue(*Target, Value);
		}
	}

	UK2Node_CallFunction* Print(int32 X, int32 Y, const FString& Text = FString())
	{
		UK2Node_CallFunction* Result = Call(X, Y, UKismetSystemLibrary::StaticClass(), TEXT("PrintString"));
		if (!Text.IsEmpty())
		{
			Default(Result, TEXT("InString"), Text);
		}
		return Result;
	}

	UK2Node_CallFunction* Literal(int32 X, int32 Y, const FString& Text)
	{
		UK2Node_CallFunction* Result = Call(X, Y, UKismetSystemLibrary::StaticClass(), TEXT("MakeLiteralString"));
		Default(Result, TEXT("Value"), Text);
		return Result;
	}

	/** Chains string appends. Each part is a literal or a node output. */
	struct FPart
	{
		FString Text;
		UEdGraphNode* Node = nullptr;
		FName PinName;
	};

	UK2Node_CallFunction* Concat(int32 X, int32 Y, const TArray<FPart>& Parts)
	{
		UK2Node_CallFunction* Previous = nullptr;
		for (int32 Index = 1; Index < Parts.Num(); ++Index)
		{
			UK2Node_CallFunction* Append = Call(X + Index * 40, Y + Index * 70, UKismetStringLibrary::StaticClass(), TEXT("Concat_StrStr"));
			auto Feed = [this, Append](const FPart& Part, FName Target)
			{
				if (Part.Node)
				{
					Link(Part.Node, Part.PinName, Append, Target);
				}
				else
				{
					Default(Append, Target, Part.Text);
				}
			};
			if (Previous)
			{
				Link(Previous, TEXT("ReturnValue"), Append, TEXT("A"));
			}
			else
			{
				Feed(Parts[0], TEXT("A"));
			}
			Feed(Parts[Index], TEXT("B"));
			Previous = Append;
		}
		return Previous;
	}

	UK2Node_CustomEvent* Event(int32 X, int32 Y, FName Name, const UFunction* Signature, const FString& Comment)
	{
		UK2Node_CustomEvent* Result = Node<UK2Node_CustomEvent>(X, Y, [Name](UK2Node_CustomEvent& N) { N.CustomFunctionName = Name; });
		check(Signature);
		Result->SetDelegateSignature(Signature);
		Result->ReconstructNode();
		Result->NodeComment = Comment;
		Result->bCommentBubbleVisible = true;
		return Result;
	}

	UEdGraph* Graph;
	const UEdGraphSchema_K2* Schema;
};

void BuildGraph(FGraphBuilder& G)
{
	UClass* Subsystem = UAshZenohSubsystem::StaticClass();
	UClass* Json = UAshZenohJsonLibrary::StaticClass();
	UClass* Epic = UJsonBlueprintFunctionLibrary::StaticClass();
	const UFunction* MessageSignature = FindObject<UFunction>(nullptr, TEXT("/Script/AshZenoh.AshZenohMessageDelegate__DelegateSignature"));
	FMulticastDelegateProperty* ErrorProperty = FindFProperty<FMulticastDelegateProperty>(Subsystem, TEXT("OnError"));

	auto GetZenoh = [&G, Subsystem](int32 X, int32 Y)
	{
		return G.Node<UK2Node_GetSubsystem>(X, Y, [Subsystem](UK2Node_GetSubsystem& N) { N.Initialize(Subsystem); });
	};
	auto MakeObject = [&G, Json](int32 X, int32 Y) { return G.Call(X, Y, Json, TEXT("MakeEmptyJsonObject")); };
	auto SetField = [&G](int32 X, int32 Y, UEdGraphNode* Object, const FString& Field, UEdGraphNode* Value, FName ValuePin)
	{
		UK2Node_CallFunction* Node = G.JsonFieldNode(X, Y, TEXT("K2Node_SetJsonField"), Field);
		G.Link(Object, TEXT("ReturnValue"), Node, TEXT("JsonObject"));
		G.Link(Value, ValuePin, Node, TEXT("Value"));
		return Node;
	};
	auto TryGet = [&G, Json](int32 X, int32 Y, FName Function, UEdGraphNode* Object, FName ObjectPin, const FString& Path)
	{
		UK2Node_CallFunction* Node = G.Call(X, Y, Json, Function);
		G.Link(Object, ObjectPin, Node, TEXT("JsonObject"));
		G.Default(Node, TEXT("Path"), Path);
		return Node;
	};

	// Startup: bind errors, open, subscribe.
	UK2Node_Event* BeginPlay = G.Node<UK2Node_Event>(0, 0, [](UK2Node_Event& N)
	{
		N.EventReference.SetExternalMember(TEXT("ReceiveBeginPlay"), AActor::StaticClass());
		N.bOverrideFunction = true;
	});
	BeginPlay->NodeComment = TEXT("Connects to QuadLink's Zenoh listener, tcp/127.0.0.1:7447 by default");
	BeginPlay->bCommentBubbleVisible = true;

	UK2Node_AddDelegate* BindError = G.Node<UK2Node_AddDelegate>(300, 0, [ErrorProperty, Subsystem](UK2Node_AddDelegate& N)
	{
		N.SetFromProperty(ErrorProperty, false, Subsystem);
	});
	G.Then(BeginPlay, BindError);
	G.Link(GetZenoh(100, 120), TEXT("ReturnValue"), BindError, TEXT("self"));
	UK2Node_CustomEvent* OnZenohError = G.Event(0, 300, TEXT("OnZenohError"), ErrorProperty->SignatureFunction, TEXT("Operation errors and rejected samples"));
	G.Link(OnZenohError, UK2Node_CustomEvent::DelegateOutputName, BindError, TEXT("Delegate"));
	UK2Node_CallFunction* PrintError = G.Print(700, 300);
	G.Then(OnZenohError, PrintError);
	G.Link(G.Concat(250, 380, { { TEXT("AshZenoh error in ") }, { {}, OnZenohError, TEXT("Operation") }, { TEXT(": ") }, { {}, OnZenohError, TEXT("Error") } }),
		TEXT("ReturnValue"), PrintError, TEXT("InString"));

	UK2Node_AsyncAction* Open = G.Node<UK2Node_AsyncAction>(600, 0, [](UK2Node_AsyncAction& N)
	{
		N.InitializeProxyFromFunction(UAshZenohOpenSessionAction::StaticClass()->FindFunctionByName(TEXT("OpenZenohSession")));
	});
	G.Then(BindError, Open);

	UK2Node_CallFunction* OpenFailed = G.Print(1000, 200);
	G.Link(Open, TEXT("Failed"), OpenFailed, TEXT("execute"));
	G.Link(G.Concat(750, 260, { { TEXT("AshZenoh could not open: ") }, { {}, Open, TEXT("Error") } }), TEXT("ReturnValue"), OpenFailed, TEXT("InString"));

	UK2Node_CustomEvent* OnMavlink = G.Event(0, 900, TEXT("OnMavlink"), MessageSignature, TEXT("All QuadLink MAVLink messages"));
	UK2Node_CustomEvent* OnInbound = G.Event(0, 2000, TEXT("OnInbound"), MessageSignature, TEXT("JSON sent to ash/sim/in"));

	auto Subscribe = [&](int32 X, const FString& Key, UK2Node_CustomEvent* Handler)
	{
		UK2Node_CallFunction* Node = G.Call(X, 0, Subsystem, TEXT("Subscribe"));
		G.Link(GetZenoh(X - 100, 150), TEXT("ReturnValue"), Node, TEXT("self"));
		G.Default(Node, TEXT("KeyExpression"), Key);
		G.Link(Handler, UK2Node_CustomEvent::DelegateOutputName, Node, TEXT("OnMessage"));
		return Node;
	};
	UK2Node_CallFunction* SubscribeMavlink = Subscribe(1000, MavlinkKey, OnMavlink);
	UK2Node_CallFunction* SubscribeInbound = Subscribe(1350, InboundKey, OnInbound);
	G.Link(Open, TEXT("Opened"), SubscribeMavlink, TEXT("execute"));
	G.Then(SubscribeMavlink, SubscribeInbound);

	auto Publish = [&](int32 X, int32 Y, UEdGraphNode* Object)
	{
		UK2Node_CallFunction* Node = G.Call(X, Y, Subsystem, TEXT("PublishJson"));
		G.Link(GetZenoh(X - 100, Y + 150), TEXT("ReturnValue"), Node, TEXT("self"));
		G.Default(Node, TEXT("Key"), OutboundKey);
		G.Link(Object, TEXT("ReturnValue"), Node, TEXT("JsonObject"));
		return Node;
	};

	UK2Node_CallFunction* Ready = MakeObject(1700, 0);
	G.Then(SubscribeInbound, Ready);
	UK2Node_CallFunction* ReadyKind = SetField(2000, 0, Ready, TEXT("kind"), G.Literal(1800, 180, TEXT("demo_ready")), TEXT("ReturnValue"));
	G.Then(Ready, ReadyKind);
	UK2Node_CallFunction* PublishReady = Publish(2350, 0, Ready);
	G.Then(ReadyKind, PublishReady);
	UK2Node_CallFunction* PrintReady = G.Print(2700, 0, TEXT("AshZenoh demo ready"));
	G.Then(PublishReady, PrintReady);

	// Shared start of both message handlers: split the message and parse it once.
	auto Parse = [&](UK2Node_CustomEvent* Handler, int32 Y, bool bHeartbeatOnly = false)
	{
		UK2Node_BreakStruct* Break = G.Node<UK2Node_BreakStruct>(250, Y + 150, [](UK2Node_BreakStruct& N)
		{
			N.StructType = FAshZenohMessage::StaticStruct();
			N.bMadeAfterOverridePinRemoval = true;
		});
		G.Link(Handler, TEXT("Message"), Break, FAshZenohMessage::StaticStruct()->GetFName());
		UK2Node_CallFunction* Load = G.Call(500, Y, Epic, TEXT("FromString"));
		G.Link(Break, TEXT("Json"), Load, TEXT("JsonString"));
		if (bHeartbeatOnly)
		{
			UK2Node_CallFunction* Match = G.Call(250, Y - 160, UKismetStringLibrary::StaticClass(), TEXT("EndsWith"));
			G.Link(Break, TEXT("Key"), Match, TEXT("SourceString"));
			G.Default(Match, TEXT("InSuffix"), TEXT("/HEARTBEAT"));
			UK2Node_IfThenElse* IsHeartbeat = G.Node<UK2Node_IfThenElse>(300, Y);
			G.Then(Handler, IsHeartbeat);
			G.Link(Match, TEXT("ReturnValue"), IsHeartbeat, TEXT("Condition"));
			G.Then(IsHeartbeat, Load);
		}
		else
		{
			G.Then(Handler, Load);
		}
		UK2Node_IfThenElse* Valid = G.Node<UK2Node_IfThenElse>(800, Y);
		G.Then(Load, Valid);
		G.Link(Load, TEXT("ReturnValue"), Valid, TEXT("Condition"));
		UK2Node_CallFunction* NotObject = G.Print(1050, Y + 200, TEXT("AshZenoh: the message is not a JSON object"));
		G.Link(Valid, TEXT("else"), NotObject, TEXT("execute"));
		return TPair<UK2Node_CallFunction*, UK2Node_IfThenElse*>(Load, Valid);
	};

	// Heartbeat: read the Ash envelope and republish a summary.
	{
		const int32 Y = 900;
		const auto [Load, Valid] = Parse(OnMavlink, Y, true);
		const FName Object = TEXT("OutJsonObject");
		auto Number = [&](int32 Row, const TCHAR* Path)
		{
			return TryGet(1100, Y + 300 + Row * 130, TEXT("TryGetJsonNumber"), Load, Object, Path);
		};
		UK2Node_CallFunction* SystemId = Number(0, TEXT("payload.system_id"));
		UK2Node_CallFunction* ComponentId = Number(1, TEXT("payload.component_id"));
		UK2Node_CallFunction* Type = Number(2, TEXT("payload.fields.type"));
		UK2Node_CallFunction* Autopilot = Number(3, TEXT("payload.fields.autopilot"));
		UK2Node_CallFunction* BaseMode = Number(4, TEXT("payload.fields.base_mode"));
		UK2Node_CallFunction* Status = Number(5, TEXT("payload.fields.system_status"));

		// Epic's Get Field reads top-level fields.
		UK2Node_CallFunction* Kind = G.JsonFieldNode(1100, Y, TEXT("K2Node_GetJsonField"), TEXT("kind"));
		G.Link(Load, Object, Kind, TEXT("JsonObject"));
		G.Link(Valid, TEXT("then"), Kind, TEXT("execute"));

		UK2Node_CallFunction* Data = MakeObject(1400, Y);
		G.Then(Kind, Data);
		UEdGraphNode* Last = Data;
		int32 X = 1700;
		auto Add = [&](UEdGraphNode* Target, const TCHAR* Field, UEdGraphNode* Value, FName ValuePin)
		{
			UK2Node_CallFunction* Node = SetField(X, Y, Target, Field, Value, ValuePin);
			G.Then(Last, Node);
			Last = Node;
			X += 300;
		};
		Add(Data, TEXT("system_id"), SystemId, TEXT("Value"));
		Add(Data, TEXT("component_id"), ComponentId, TEXT("Value"));
		Add(Data, TEXT("type"), Type, TEXT("Value"));
		Add(Data, TEXT("autopilot"), Autopilot, TEXT("Value"));
		Add(Data, TEXT("base_mode"), BaseMode, TEXT("Value"));
		Add(Data, TEXT("system_status"), Status, TEXT("Value"));

		UK2Node_CallFunction* Envelope = MakeObject(X, Y);
		G.Then(Last, Envelope);
		Last = Envelope;
		X += 300;
		Add(Envelope, TEXT("kind"), G.Literal(X, Y + 200, TEXT("heartbeat_seen")), TEXT("ReturnValue"));
		Add(Envelope, TEXT("payload"), Data, TEXT("ReturnValue"));
		UK2Node_CallFunction* Send = Publish(X, Y, Envelope);
		G.Then(Last, Send);
		UK2Node_CallFunction* Show = G.Print(X + 300, Y);
		// A key makes the line update in place.
		G.Default(Show, TEXT("Key"), TEXT("AshHeartbeat"));
		G.Then(Send, Show);
		auto Whole = [&](UEdGraphNode* Source)
		{
			UK2Node_CallFunction* Round = G.Call(X - 900, Y + 500, UKismetMathLibrary::StaticClass(), TEXT("Round64"));
			G.Link(Source, TEXT("Value"), Round, TEXT("A"));
			return Round;
		};
		G.Link(G.Concat(X - 600, Y + 300, {
				{ {}, Kind, TEXT("OutValue") },
				{ TEXT(" system=") }, { {}, Whole(SystemId), TEXT("ReturnValue") },
				{ TEXT(" component=") }, { {}, Whole(ComponentId), TEXT("ReturnValue") },
				{ TEXT(" type=") }, { {}, Whole(Type), TEXT("ReturnValue") },
				{ TEXT(" autopilot=") }, { {}, Whole(Autopilot), TEXT("ReturnValue") },
				{ TEXT(" base_mode=") }, { {}, Whole(BaseMode), TEXT("ReturnValue") },
				{ TEXT(" system_status=") }, { {}, Whole(Status), TEXT("ReturnValue") },
			}), TEXT("ReturnValue"), Show, TEXT("InString"));
	}

	// Inbound: "command": "reconnect" closes and reopens the session; anything else is echoed.
	{
		const int32 Y = 2000;
		const auto [Load, Valid] = Parse(OnInbound, Y);
		const FName Object = TEXT("OutJsonObject");

		UK2Node_CallFunction* Command = TryGet(850, Y + 350, TEXT("TryGetJsonString"), Load, Object, TEXT("command"));
		UK2Node_CallFunction* IsReconnect = G.Call(1100, Y + 350, UKismetStringLibrary::StaticClass(), TEXT("EqualEqual_StrStr"));
		G.Link(Command, TEXT("Value"), IsReconnect, TEXT("A"));
		G.Default(IsReconnect, TEXT("B"), TEXT("reconnect"));
		UK2Node_IfThenElse* Reconnect = G.Node<UK2Node_IfThenElse>(1100, Y);
		G.Link(Valid, TEXT("then"), Reconnect, TEXT("execute"));
		G.Link(IsReconnect, TEXT("ReturnValue"), Reconnect, TEXT("Condition"));

		UK2Node_AsyncAction* Close = G.Node<UK2Node_AsyncAction>(1400, Y - 250, [](UK2Node_AsyncAction& N)
		{
			N.InitializeProxyFromFunction(UAshZenohCloseSessionAction::StaticClass()->FindFunctionByName(TEXT("CloseZenohSession")));
		});
		G.Link(Reconnect, TEXT("then"), Close, TEXT("execute"));
		G.Link(Close, TEXT("Closed"), Open, TEXT("execute"));

		UK2Node_CallFunction* Envelope = MakeObject(1400, Y);
		G.Link(Reconnect, TEXT("else"), Envelope, TEXT("execute"));
		UEdGraphNode* Last = Envelope;
		int32 X = 1700;
		auto Chain = [&](UK2Node_CallFunction* Node)
		{
			G.Then(Last, Node);
			Last = Node;
			X += 300;
			return Node;
		};
		auto Add = [&](const TCHAR* Field, UEdGraphNode* Value, FName ValuePin)
		{
			Chain(SetField(X, Y, Envelope, Field, Value, ValuePin));
		};

		Add(TEXT("kind"), G.Literal(X, Y + 200, TEXT("echo")), TEXT("ReturnValue"));
		// The whole parsed object, so nesting, arrays, nulls and Unicode round-trip.
		Add(TEXT("payload"), Load, Object);
		Add(TEXT("text"), TryGet(X, Y + 300, TEXT("TryGetJsonString"), Load, Object, TEXT("text")), TEXT("Value"));
		Add(TEXT("first_item"), TryGet(X, Y + 450, TEXT("TryGetJsonString"), Load, Object, TEXT("items.0.name")), TEXT("Value"));
		Add(TEXT("nested"), TryGet(X, Y + 600, TEXT("TryGetJsonObject"), Load, Object, TEXT("nested.deeper")), TEXT("Value"));
		Add(TEXT("missing_is_null"), TryGet(X, Y + 750, TEXT("IsJsonNull"), Load, Object, TEXT("nothing")), TEXT("ReturnValue"));

		// Epic's Get Field and Set Field with an array of numbers.
		UK2Node_CallFunction* HasSamples = G.Call(X, Y + 500, Epic, TEXT("HasField"));
		G.Link(Load, Object, HasSamples, TEXT("JsonObject"));
		G.Default(HasSamples, TEXT("FieldName"), TEXT("samples"));
		Chain(HasSamples);
		UK2Node_IfThenElse* WithSamples = G.Node<UK2Node_IfThenElse>(X, Y);
		X += 300;
		G.Then(Last, WithSamples);
		G.Link(HasSamples, TEXT("ReturnValue"), WithSamples, TEXT("Condition"));

		UK2Node_CallFunction* Samples = G.JsonFieldNode(X, Y, TEXT("K2Node_GetJsonField"), TEXT("samples"));
		G.Link(Load, Object, Samples, TEXT("JsonObject"));
		// A typed input gives the wildcard output its array type, so this link comes first.
		UK2Node_CallFunction* Max = G.Call(X, Y + 350, UKismetMathLibrary::StaticClass(), TEXT("MaxOfFloatArray"));
		G.Link(Samples, TEXT("OutValue"), Max, TEXT("FloatArray"));
		G.Link(WithSamples, TEXT("then"), Samples, TEXT("execute"));
		Last = Samples;
		X += 300;
		UK2Node_CallArrayFunction* Length = G.Node<UK2Node_CallArrayFunction>(X, Y + 200, [](UK2Node_CallArrayFunction& N)
		{
			N.SetFromFunction(UKismetArrayLibrary::StaticClass()->FindFunctionByName(TEXT("Array_Length")));
		});
		G.Link(Samples, TEXT("OutValue"), Length, TEXT("TargetArray"));
		Add(TEXT("sample_count"), Length, TEXT("ReturnValue"));
		Add(TEXT("samples"), Samples, TEXT("OutValue"));
		Add(TEXT("sample_max"), Max, TEXT("MaxValue"));

		UK2Node_CallFunction* Null = G.Call(X, Y, Json, TEXT("SetJsonNull"));
		G.Link(Envelope, TEXT("ReturnValue"), Null, TEXT("JsonObject"));
		G.Default(Null, TEXT("FieldName"), TEXT("explicit_null"));
		Chain(Null);
		G.Link(WithSamples, TEXT("else"), Null, TEXT("execute"));
		Chain(Publish(X, Y, Envelope));
		UK2Node_CallFunction* Echoed = G.Print(X, Y, TEXT("AshZenoh echoed a message to ash/sim/demo"));
		G.Default(Echoed, TEXT("Key"), TEXT("AshEcho"));
		Chain(Echoed);
	}
}

bool DeleteExisting(const TCHAR* Package, const FString& Extension)
{
	const FString File = FPackageName::LongPackageNameToFilename(Package, Extension);
	return !IFileManager::Get().FileExists(*File) || IFileManager::Get().Delete(*File);
}

UBlueprint* BuildBlueprint()
{
	UPackage* Package = CreatePackage(BlueprintPackage);
	UBlueprint* Blueprint = FKismetEditorUtilities::CreateBlueprint(AActor::StaticClass(), Package, TEXT("BP_AshZenohDemo"),
		BPTYPE_Normal, UBlueprint::StaticClass(), UBlueprintGeneratedClass::StaticClass());
	UEdGraph* Graph = FBlueprintEditorUtils::FindEventGraph(Blueprint);
	// Drop the greyed-out placeholder events.
	for (UEdGraphNode* Node : TArray<UEdGraphNode*>(Graph->Nodes))
	{
		Graph->RemoveNode(Node);
	}

	FGraphBuilder Builder(Graph);
	BuildGraph(Builder);
	FKismetEditorUtilities::CompileBlueprint(Blueprint);
	if (Builder.bFailed || Blueprint->Status != BS_UpToDate)
	{
		UE_LOG(LogAshZenohDemo, Error, TEXT("BP_AshZenohDemo did not compile cleanly (status %d)"), static_cast<int32>(Blueprint->Status));
		return nullptr;
	}

	FSavePackageArgs Args;
	Args.TopLevelFlags = RF_Public | RF_Standalone;
	const FString File = FPackageName::LongPackageNameToFilename(BlueprintPackage, FPackageName::GetAssetPackageExtension());
	return UPackage::SavePackage(Package, Blueprint, *File, Args) ? Blueprint : nullptr;
}

bool BuildMap(UBlueprint* Blueprint)
{
	UWorld* World = UEditorLoadingAndSavingUtils::NewBlankMap(false);
	if (!World)
	{
		return false;
	}

	AStaticMeshActor* Floor = World->SpawnActor<AStaticMeshActor>(FVector::ZeroVector, FRotator::ZeroRotator);
	Floor->GetStaticMeshComponent()->SetStaticMesh(LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Plane.Plane")));
	Floor->SetActorScale3D(FVector(30.0));
	World->SpawnActor<ADirectionalLight>(FVector(0, 0, 600), FRotator(-50, 30, 0));
	World->SpawnActor<APlayerStart>(FVector(-600, 0, 150), FRotator::ZeroRotator);

	ATextRenderActor* Label = World->SpawnActor<ATextRenderActor>(FVector(100, 0, 200), FRotator(0, 180, 0));
	UTextRenderComponent* Text = Label->GetTextRender();
	Text->SetText(FText::FromString(TEXT("AshZenoh demo<br>Messages print on screen and in the Output Log<br>F7 shows the diagnostics panels, F6 gives them the mouse")));
	Text->SetHorizontalAlignment(EHTA_Center);
	Text->SetWorldSize(30.0f);

	World->SpawnActor<AActor>(Blueprint->GeneratedClass, FVector(0, 0, 100), FRotator::ZeroRotator);
	return UEditorLoadingAndSavingUtils::SaveMap(World, MapPackage);
}
}

int32 UAshZenohDemoCommandlet::Main(const FString& Params)
{
	if (!DeleteExisting(BlueprintPackage, FPackageName::GetAssetPackageExtension())
		|| !DeleteExisting(MapPackage, FPackageName::GetMapPackageExtension()))
	{
		UE_LOG(LogAshZenohDemo, Error, TEXT("Could not replace the existing demo assets"));
		return 1;
	}
	UBlueprint* Blueprint = BuildBlueprint();
	if (!Blueprint || !BuildMap(Blueprint))
	{
		return 1;
	}
	UE_LOG(LogAshZenohDemo, Display, TEXT("Generated %s and %s"), BlueprintPackage, MapPackage);
	return 0;
}

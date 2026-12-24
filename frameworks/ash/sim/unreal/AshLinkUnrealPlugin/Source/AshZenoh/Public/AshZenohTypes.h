#pragma once

#include "CoreMinimal.h"
#include "AshZenohTypes.generated.h"

UENUM(BlueprintType)
enum class EAshZenohSessionState : uint8
{
	Closed,
	Opening,
	Open,
	Closing,
};

/** Peer session settings. Multicast scouting is always disabled; endpoints are explicit. */
USTRUCT(BlueprintType)
struct ASHZENOH_API FAshZenohSessionConfig
{
	GENERATED_BODY()

	/** Endpoints to dial, for example tcp/127.0.0.1:7447 (QuadLink's listener). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh")
	TArray<FString> ConnectEndpoints = { TEXT("tcp/127.0.0.1:7447") };

	/**
	 * Endpoints to accept connections on. Peers do not forward data for each other, so the default
	 * loopback listener (any free port) lets other peers of QuadLink discover this one through
	 * gossip and receive what it publishes. Empty means do not listen.
	 */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh")
	TArray<FString> ListenEndpoints = { TEXT("tcp/127.0.0.1:0") };

	/** Fail Open Session if the connect endpoints are unreachable within the timeout. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh")
	bool bRequireConnection = true;

	/** Clamped to 100..30000. Stopping play while a session is opening waits at most this long. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh", meta = (ClampMin = "100", ClampMax = "30000"))
	int32 ConnectTimeoutMs = 3000;

	/** Capacity of the queue between Zenoh's threads and the game thread. The oldest sample is dropped when full. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh", meta = (ClampMin = "1"))
	int32 MaxQueuedMessages = 1024;

	/** Byte bound for the same queue. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh", meta = (ClampMin = "1"))
	int32 MaxQueuedBytes = 16 * 1024 * 1024;

	/** Larger samples are dropped before they are copied. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh", meta = (ClampMin = "1"))
	int32 MaxPayloadBytes = 1024 * 1024;

	/** Game-thread delivery budget. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Zenoh", meta = (ClampMin = "1"))
	int32 MaxMessagesPerFrame = 64;
};

USTRUCT(BlueprintType)
struct ASHZENOH_API FAshZenohSubscriptionHandle
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int32 Id = 0;
};

USTRUCT(BlueprintType)
struct ASHZENOH_API FAshZenohMessage
{
	GENERATED_BODY()

	/** Concrete key the sample was published on. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	FString Key;

	/** Validated JSON text. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	FString Json;

	/** Encoding declared by the publisher. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	FString Encoding;

	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	FAshZenohSubscriptionHandle Subscription;

	/** Local time at which the sample arrived from Zenoh, before queueing. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	FDateTime ReceivedAt;
};

/** Counters for the current session, or the last one after it closes. */
USTRUCT(BlueprintType)
struct ASHZENOH_API FAshZenohStats
{
	GENERATED_BODY()

	/** Samples that arrived from Zenoh. Greater than zero means data is actually flowing. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int64 Received = 0;

	/** Messages handed to Blueprint events. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int64 Delivered = 0;

	/** Samples discarded because the queue or payload bound was exceeded. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int64 Dropped = 0;

	/** Samples rejected because they are not UTF-8 JSON. */
	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int64 Invalid = 0;

	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int64 Published = 0;

	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int32 Queued = 0;

	UPROPERTY(BlueprintReadOnly, Category = "Zenoh")
	int32 Subscriptions = 0;
};

DECLARE_DYNAMIC_DELEGATE_OneParam(FAshZenohMessageDelegate, const FAshZenohMessage&, Message);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FAshZenohStateEvent, EAshZenohSessionState, State, const FString&, Detail);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FAshZenohErrorEvent, const FString&, Operation, const FString&, Error);

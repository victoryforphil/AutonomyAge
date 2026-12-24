#pragma once

#include "AshZenohInbox.h"
#include "AshZenohTypes.h"
#include "CoreMinimal.h"

namespace AshZenoh
{
/**
 * Byte-oriented wrapper around one zenoh-c session; the only code that includes zenoh-c.
 * Codecs live above it. Open and destruction block, so call them off the game thread.
 */
class FTransport
{
public:
	/** Called on a Zenoh thread. */
	using FOnSample = TFunction<void(FString&& Key, FString&& Encoding, TArray<uint8>&& Payload)>;
	using FOnOversize = TFunction<void()>;

	static TUniquePtr<FTransport> Open(const FAshZenohSessionConfig& Config, FString& OutError);

	/** Undeclares subscribers and closes the session. */
	~FTransport();

	/** Returns zero on failure. */
	uint32 Subscribe(const FString& KeyExpression, int32 MaxPayloadBytes, FOnSample OnSample, FOnOversize OnOversize, FString& OutError);
	void Unsubscribe(uint32 Id);
	bool PutJson(const FString& Key, TConstArrayView<uint8> Payload, FString& OutError);

private:
	struct FImpl;
	explicit FTransport(TUniquePtr<FImpl>&& InImpl);
	TUniquePtr<FImpl> Impl;
};
}

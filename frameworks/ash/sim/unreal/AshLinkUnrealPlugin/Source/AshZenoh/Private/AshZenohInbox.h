#pragma once

#include "Containers/Deque.h"
#include "CoreMinimal.h"
#include "HAL/CriticalSection.h"
#include "Misc/ScopeLock.h"

namespace AshZenoh
{
struct FSample
{
	int32 Subscription = 0;
	FString Key;
	FString Encoding;
	FDateTime ReceivedAt;
	TArray<uint8> Payload;
	/** Non-empty when the sample is rejected; Payload is then empty. */
	FString Error;

	int64 Bytes() const { return Payload.Num() + (Key.Len() + Encoding.Len() + Error.Len()) * sizeof(TCHAR); }
};

/** Bounded drop-oldest queue shared by Zenoh's callback threads and the game thread. */
class FInbox
{
public:
	FInbox(int32 InMaxCount, int64 InMaxBytes) : MaxCount(InMaxCount), MaxBytes(InMaxBytes) {}

	void Push(FSample&& Sample)
	{
		FScopeLock Lock(&Mutex);
		if (bStopped)
		{
			return;
		}
		++Received;
		Invalid += Sample.Error.IsEmpty() ? 0 : 1;
		const int64 Size = Sample.Bytes();
		if (Size > MaxBytes)
		{
			++Dropped;
			return;
		}
		while (!Items.IsEmpty() && (Items.Num() >= MaxCount || QueuedBytes + Size > MaxBytes))
		{
			QueuedBytes -= Items.First().Bytes();
			Items.PopFirst();
			++Dropped;
		}
		QueuedBytes += Size;
		Items.PushLast(MoveTemp(Sample));
	}

	/** Account for a sample rejected before it was copied. */
	void Reject()
	{
		FScopeLock Lock(&Mutex);
		if (!bStopped)
		{
			++Received;
			++Dropped;
		}
	}

	bool Pop(FSample& Out)
	{
		FScopeLock Lock(&Mutex);
		if (bStopped || Items.IsEmpty())
		{
			return false;
		}
		Out = MoveTemp(Items.First());
		QueuedBytes -= Out.Bytes();
		Items.PopFirst();
		return true;
	}

	void Stop()
	{
		FScopeLock Lock(&Mutex);
		bStopped = true;
		Items.Empty();
		QueuedBytes = 0;
	}

	void Counts(int64& OutReceived, int64& OutDropped, int64& OutInvalid, int32& OutQueued) const
	{
		FScopeLock Lock(&Mutex);
		OutReceived = Received;
		OutDropped = Dropped;
		OutInvalid = Invalid;
		OutQueued = Items.Num();
	}

private:
	mutable FCriticalSection Mutex;
	TDeque<FSample> Items;
	const int32 MaxCount;
	const int64 MaxBytes;
	int64 QueuedBytes = 0;
	int64 Received = 0;
	int64 Dropped = 0;
	int64 Invalid = 0;
	bool bStopped = false;
};
}

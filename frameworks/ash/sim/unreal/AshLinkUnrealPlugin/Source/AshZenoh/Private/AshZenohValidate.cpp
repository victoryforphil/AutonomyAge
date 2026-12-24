#include "AshZenohValidate.h"

namespace AshZenoh
{
namespace
{
class FJsonScanner
{
public:
	explicit FJsonScanner(TConstArrayView<uint8> InText) : Text(InText) {}

	bool Document(FString& OutError)
	{
		SkipSpace();
		const bool bValid = Value(0);
		if (bValid)
		{
			SkipSpace();
			if (At == Text.Num())
			{
				return true;
			}
			Reason = TEXT("unexpected data after the JSON value");
		}
		OutError = FString::Printf(TEXT("%s at byte %d"), Reason, At);
		return false;
	}

private:
	TConstArrayView<uint8> Text;
	int32 At = 0;
	const TCHAR* Reason = TEXT("invalid JSON");

	int32 Peek() const { return At < Text.Num() ? Text[At] : -1; }

	bool Fail(const TCHAR* Why)
	{
		Reason = Why;
		return false;
	}

	bool Take(uint8 Expected)
	{
		if (Peek() != Expected)
		{
			return false;
		}
		++At;
		return true;
	}

	void SkipSpace()
	{
		while (Peek() == ' ' || Peek() == '\t' || Peek() == '\r' || Peek() == '\n')
		{
			++At;
		}
	}

	bool Literal(const ANSICHAR* Word)
	{
		for (; *Word; ++Word)
		{
			if (!Take(static_cast<uint8>(*Word)))
			{
				return Fail(TEXT("invalid literal"));
			}
		}
		return true;
	}

	bool Digits()
	{
		const int32 Start = At;
		while (Peek() >= '0' && Peek() <= '9')
		{
			++At;
		}
		return At > Start || Fail(TEXT("invalid number"));
	}

	bool Number()
	{
		Take('-');
		if (!Take('0') && !Digits())
		{
			return false;
		}
		if (Take('.') && !Digits())
		{
			return false;
		}
		if (Take('e') || Take('E'))
		{
			if (!Take('+'))
			{
				Take('-');
			}
			return Digits();
		}
		return true;
	}

	bool Utf8Sequence()
	{
		const uint8 Lead = Text[At];
		int32 Length = 0;
		uint8 Low = 0x80;
		uint8 High = 0xBF;
		if (Lead >= 0xC2 && Lead <= 0xDF)
		{
			Length = 2;
		}
		else if (Lead >= 0xE0 && Lead <= 0xEF)
		{
			Length = 3;
			Low = Lead == 0xE0 ? 0xA0 : 0x80;
			High = Lead == 0xED ? 0x9F : 0xBF;
		}
		else if (Lead >= 0xF0 && Lead <= 0xF4)
		{
			Length = 4;
			Low = Lead == 0xF0 ? 0x90 : 0x80;
			High = Lead == 0xF4 ? 0x8F : 0xBF;
		}
		if (Length == 0 || At + Length > Text.Num() || Text[At + 1] < Low || Text[At + 1] > High)
		{
			return Fail(TEXT("invalid UTF-8"));
		}
		for (int32 Index = 2; Index < Length; ++Index)
		{
			if ((Text[At + Index] & 0xC0) != 0x80)
			{
				return Fail(TEXT("invalid UTF-8"));
			}
		}
		At += Length;
		return true;
	}

	bool String()
	{
		if (!Take('"'))
		{
			return Fail(TEXT("expected a string"));
		}
		while (At < Text.Num())
		{
			const uint8 Byte = Text[At];
			if (Byte == '"')
			{
				++At;
				return true;
			}
			if (Byte < 0x20)
			{
				return Fail(TEXT("unescaped control character"));
			}
			if (Byte >= 0x80)
			{
				if (!Utf8Sequence())
				{
					return false;
				}
				continue;
			}
			++At;
			if (Byte != '\\')
			{
				continue;
			}
			if (Take('u'))
			{
				for (int32 Index = 0; Index < 4; ++Index, ++At)
				{
					if (!FChar::IsHexDigit(static_cast<TCHAR>(Peek() < 0 ? 0 : Peek())))
					{
						return Fail(TEXT("invalid unicode escape"));
					}
				}
			}
			else if (!(Take('"') || Take('\\') || Take('/') || Take('b') || Take('f') || Take('n') || Take('r') || Take('t')))
			{
				return Fail(TEXT("invalid escape"));
			}
		}
		return Fail(TEXT("unterminated string"));
	}

	bool Value(int32 Depth)
	{
		switch (Peek())
		{
		case '{': return Container(Depth + 1, '}', true);
		case '[': return Container(Depth + 1, ']', false);
		case '"': return String();
		case 't': return Literal("true");
		case 'f': return Literal("false");
		case 'n': return Literal("null");
		case -1: return Fail(TEXT("unexpected end of input"));
		default:
			return Peek() == '-' || (Peek() >= '0' && Peek() <= '9') ? Number() : Fail(TEXT("unexpected character"));
		}
	}

	bool Container(int32 Depth, uint8 Close, bool bObject)
	{
		if (Depth > MaxJsonDepth)
		{
			return Fail(TEXT("nesting is too deep"));
		}
		++At;
		SkipSpace();
		if (Take(Close))
		{
			return true;
		}
		for (;;)
		{
			SkipSpace();
			if (bObject)
			{
				if (!String())
				{
					return false;
				}
				SkipSpace();
				if (!Take(':'))
				{
					return Fail(TEXT("expected ':'"));
				}
				SkipSpace();
			}
			if (!Value(Depth))
			{
				return false;
			}
			SkipSpace();
			if (Take(Close))
			{
				return true;
			}
			if (!Take(','))
			{
				return Fail(TEXT("expected ',' or the closing bracket"));
			}
		}
	}
};
}

bool ValidateJson(TConstArrayView<uint8> Utf8, FString& OutError)
{
	return FJsonScanner(Utf8).Document(OutError);
}
}

"""Encode typed application payloads for transport."""

from __future__ import annotations

import json
from collections.abc import Callable
from dataclasses import asdict, dataclass, is_dataclass
from typing import Any, Protocol, TypeVar

T = TypeVar("T")


class PacketCodec(Protocol):
    """A wire codec for the packet envelope."""

    def encode(self, envelope: dict[str, Any]) -> bytes: ...

    def decode(self, data: bytes) -> object: ...


def _invalid_json_constant(value: str) -> None:
    raise ValueError(f"{value} is not valid JSON")


class JsonCodec:
    def encode(self, envelope: dict[str, Any]) -> bytes:
        return json.dumps(
            envelope, ensure_ascii=False, allow_nan=False, separators=(",", ":")
        ).encode("utf-8")

    def decode(self, data: bytes) -> object:
        return json.loads(data.decode("utf-8"), parse_constant=_invalid_json_constant)


_JSON = JsonCodec()


@dataclass(frozen=True)
class Packet:
    kind: str
    payload: Any

    def __post_init__(self) -> None:
        if not isinstance(self.kind, str) or not self.kind.strip():
            raise ValueError("packet kind must be a non-empty string")

    @classmethod
    def from_value(cls, kind: str, value: Any) -> Packet:
        """Use dataclass fields or an already serializable payload."""
        payload = (
            asdict(value)
            if is_dataclass(value) and not isinstance(value, type)
            else value
        )
        return cls(kind, payload)

    def to_model(self, factory: Callable[..., T]) -> T:
        """Rebuild an object with a caller-supplied constructor."""
        if not isinstance(self.payload, dict):
            raise ValueError("a model constructor requires an object payload")
        return factory(**self.payload)

    def to_bytes(self, codec: PacketCodec = _JSON) -> bytes:
        return codec.encode({"kind": self.kind, "payload": self.payload})

    @classmethod
    def from_bytes(cls, data: bytes, codec: PacketCodec = _JSON) -> Packet:
        envelope = codec.decode(data)
        if not isinstance(envelope, dict) or not {"kind", "payload"} <= envelope.keys():
            raise ValueError("a packet must contain kind and payload")
        return cls(envelope["kind"], envelope["payload"])

    def to_json(self) -> str:
        return self.to_bytes().decode("utf-8")

    @classmethod
    def from_json(cls, text: str) -> Packet:
        return cls.from_bytes(text.encode("utf-8"))

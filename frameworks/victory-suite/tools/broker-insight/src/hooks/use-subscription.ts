import { useEffect, useRef, useState } from "react";
import type { Connection, Message, SocketStatus } from "../../shared/workbench";

export const captureLimit = 300;
const rateWindow = 10000;
const emptyRateHistory: (number | null)[] = Array(30).fill(null);

interface Capture {
  messages: Message[];
  count: number;
}

const emptyCapture: Capture = { messages: [], count: 0 };

export function useSubscription(connection: Connection | undefined, running: boolean) {
  const { id, endpoint, key } = connection ?? {};
  const [capture, setCapture] = useState(emptyCapture);
  const [status, setStatus] = useState<SocketStatus>("connecting");
  const [notice, setNotice] = useState("");
  const [rate, setRate] = useState(0);
  const [rateHistory, setRateHistory] = useState(emptyRateHistory);
  const arrivals = useRef<number[]>([]);
  const nextId = useRef(1);

  useEffect(() => {
    arrivals.current = [];
    setCapture(emptyCapture);
    setRate(0);
    setRateHistory(emptyRateHistory);
    setNotice("");
  }, [id, endpoint, key]);

  useEffect(() => {
    if (!running || endpoint === undefined || !key) return;
    setStatus("connecting");
    setNotice("");
    const source = new EventSource(`/api/subscribe?${new URLSearchParams({ endpoint, key })}`);
    source.addEventListener("status", (event: MessageEvent<string>) => {
      setStatus(JSON.parse(event.data));
    });
    source.addEventListener("notice", (event: MessageEvent<string>) => {
      setNotice(JSON.parse(event.data));
    });
    source.onmessage = (event: MessageEvent<string>) => {
      const message: Message = JSON.parse(event.data);
      const captured = { ...message, id: String(nextId.current++) };
      const now = Date.now();
      arrivals.current.push(now);
      setCapture((current) => ({
        count: current.count + 1,
        messages: [captured, ...current.messages.slice(0, captureLimit - 1)],
      }));
    };
    source.onerror = () => {
      setStatus("reconnecting");
      if (source.readyState === EventSource.CLOSED) {
        setNotice("The bridge closed this subscription. Pause and resume to retry.");
      }
    };
    return () => source.close();
  }, [id, endpoint, key, running]);

  useEffect(() => {
    if (!running || endpoint === undefined || !key) return;
    const timer = setInterval(() => {
      const cutoff = Date.now() - rateWindow;
      arrivals.current = arrivals.current.filter((at) => at > cutoff);
      const sample = arrivals.current.length / (rateWindow / 1000);
      setRate(sample);
      setRateHistory(history => [...history.slice(1), sample]);
    }, 1000);
    return () => clearInterval(timer);
  }, [endpoint, key, running]);

  function clear() {
    arrivals.current = [];
    setRate(0);
    setRateHistory(emptyRateHistory);
    setCapture(emptyCapture);
  }

  return { ...capture, rateHistory, rate: running ? rate : 0, status: running ? status : "paused" as const, notice, clear };
}

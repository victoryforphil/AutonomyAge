"use client";

import { useEffect, useId, useRef, useState, type DragEvent } from "react";

export type FileRejectionReason = "type" | "size" | "count";

export interface FileRejection {
  file: File;
  reason: FileRejectionReason;
}

export interface FileDropProps {
  label: string;
  accept?: string;
  multiple?: boolean;
  maxSize?: number;
  disabled?: boolean;
  onFiles: (files: File[]) => void;
  onReject?: (rejections: FileRejection[]) => void;
}

function sizeText(size: number) {
  const units = ["B", "KB", "MB", "GB"];
  const index = Math.min(3, size > 0 ? Math.max(0, Math.floor(Math.log10(size) / 3)) : 0);
  return `${(size / (1000 ** index)).toLocaleString("en-US", { maximumFractionDigits: 1 })} ${units[index]}`;
}

function accepts(file: File, patterns: readonly string[]) {
  const name = file.name.toLowerCase();
  const type = file.type.toLowerCase();
  return patterns.length === 0 || patterns.some(pattern =>
    pattern.startsWith(".") ? name.endsWith(pattern)
      : pattern.endsWith("/*") ? type.startsWith(pattern.slice(0, -1)) : type === pattern);
}

function names(files: readonly File[]) {
  const first = files.slice(0, 3).map(file => file.name).join(", ");
  return files.length > 3 ? `${first} and ${files.length - 3} more` : first;
}

function FileDropMessages({ rejections, maxSize }: { rejections: readonly FileRejection[]; maxSize?: number }) {
  return <>
    <strong>{rejections.length} {rejections.length === 1 ? "file" : "files"} rejected.</strong>
    {(["type", "size", "count"] as const).map(reason => {
      const rejected = rejections.filter(entry => entry.reason === reason).map(entry => entry.file);
      if (!rejected.length) return null;
      const files = <span className="iu-data">{names(rejected)}</span>;
      if (reason === "type") return <span key={reason}>Wrong type: {files}.</span>;
      if (reason === "count") return <span key={reason}>Only one file allowed: {files}.</span>;
      return <span key={reason}>Too large: {files} {rejected.length === 1 ? "is" : "are"} over {sizeText(maxSize!)}.</span>;
    })}
  </>;
}

const fileDrag = (event: DragEvent<HTMLDivElement>) => Array.from(event.dataTransfer.types).includes("Files");

export function FileDrop({ label, accept, multiple = false, maxSize, disabled = false, onFiles, onReject }: FileDropProps) {
  const errorId = useId();
  const depth = useRef(0);
  const [dragCount, setDragCount] = useState<number | null>(null);
  const [rejections, setRejections] = useState<FileRejection[]>([]);
  const types = accept?.split(",").map(item => item.trim()).filter(Boolean) ?? [];
  const patterns = types.map(item => item.toLowerCase());
  const threshold = maxSize !== undefined && Number.isFinite(maxSize) && maxSize >= 0 ? maxSize : undefined;
  const hint = [...types, ...(threshold === undefined ? [] : [`up to ${sizeText(threshold)}`])].join(" · ");
  const over = dragCount !== null && !disabled;
  const hasErrors = rejections.length > 0;
  const visibleState = over ? "over" : hasErrors ? "rejected" : "idle";

  useEffect(() => {
    if (disabled) {
      depth.current = 0;
      setDragCount(null);
    }
  }, [disabled]);

  function receive(files: FileList | null) {
    if (disabled) return;
    const allowed: File[] = [];
    const refused: FileRejection[] = [];
    for (const file of Array.from(files ?? [])) {
      if (!accepts(file, patterns)) refused.push({ file, reason: "type" });
      else if (threshold !== undefined && file.size > threshold) refused.push({ file, reason: "size" });
      else if (!multiple && allowed.length) refused.push({ file, reason: "count" });
      else allowed.push(file);
    }
    setRejections(refused);
    if (allowed.length) onFiles(allowed);
    if (refused.length) onReject?.(refused);
  }

  function onDragEnter(event: DragEvent<HTMLDivElement>) {
    if (!fileDrag(event) || disabled) return;
    if (depth.current++ === 0) setRejections([]);
    setDragCount(event.dataTransfer.items.length);
  }

  function onDragOver(event: DragEvent<HTMLDivElement>) {
    if (!fileDrag(event)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = disabled ? "none" : "copy";
    if (!disabled) setDragCount(event.dataTransfer.items.length);
  }

  function onDragLeave(event: DragEvent<HTMLDivElement>) {
    if (!fileDrag(event) || disabled) return;
    depth.current = Math.max(0, depth.current - 1);
    if (depth.current === 0) setDragCount(null);
  }

  function onDrop(event: DragEvent<HTMLDivElement>) {
    if (!fileDrag(event)) return;
    event.preventDefault();
    depth.current = 0;
    setDragCount(null);
    receive(event.dataTransfer.files);
  }

  return <div className="iu-filedrop" data-state={visibleState} data-disabled={disabled}
    onDragEnter={onDragEnter} onDragOver={onDragOver} onDragLeave={onDragLeave} onDrop={onDrop}>
    <label className="iu-filedrop-zone">
      <input className="iu-filedrop-input iu-sr" type="file" aria-label={label} aria-describedby={hasErrors ? errorId : undefined}
        accept={accept} multiple={multiple} disabled={disabled} onChange={event => {
          receive(event.currentTarget.files);
          event.currentTarget.value = "";
        }} />
      <svg className="iu-filedrop-icon" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 15V4M7 9l5-5 5 5M4 15v5h16v-5" />
      </svg>
      <span className="iu-filedrop-text">
        <span className="iu-filedrop-title">{label}</span>
        <span className="iu-filedrop-hint">{over
          ? multiple ? dragCount > 0 ? `Release to add ${dragCount} ${dragCount === 1 ? "file" : "files"}` : "Release to add files"
            : "Release to add the file"
          : <>Drop {multiple ? "files" : "a file"} here or <span className="iu-filedrop-browse">browse</span></>}</span>
        {hint && <span className="iu-filedrop-accept">{hint}</span>}
      </span>
    </label>
    {hasErrors && <p className="iu-filedrop-error" id={errorId} role="alert">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3 2 21h20L12 3zM12 9v5m0 3v1" /></svg>
      <span className="iu-filedrop-messages"><FileDropMessages rejections={rejections} maxSize={threshold} /></span>
    </p>}
  </div>;
}

import type { CSSProperties, ReactNode } from "react";

export interface ViewportFrameProps {
  label: string;
  children?: ReactNode;
  tools?: ReactNode;
  toolsLabel?: string;
  metadata?: ReactNode;
  status?: ReactNode;
  reticle?: boolean;
  aspectRatio?: string;
  emptyTitle?: string;
  emptyMessage?: string;
}

const reticlePath = "M20 4v11M20 25v11M4 20h11M25 20h11";
const hasSlot = (slot: ReactNode) => slot != null && slot !== false;

export function ViewportFrame({
  label, children, tools, toolsLabel = "Viewport tools", metadata, status, reticle = false, aspectRatio,
  emptyTitle = "No image", emptyMessage = "No source is connected.",
}: ViewportFrameProps) {
  return <section className="iu-viewport" aria-label={label}
    style={aspectRatio ? { "--iu-viewport-ratio": aspectRatio } as CSSProperties : undefined}>
    <div className="iu-viewport-content">
      {hasSlot(children) ? children : <div className="iu-viewport-empty">
        <strong className="iu-label">{emptyTitle}</strong><p>{emptyMessage}</p>
      </div>}
    </div>
    {reticle && <svg className="iu-viewport-reticle" viewBox="0 0 40 40" aria-hidden="true">
      <path className="iu-viewport-reticle-halo" d={reticlePath} /><path className="iu-viewport-reticle-core" d={reticlePath} />
    </svg>}
    {hasSlot(status) && <div className="iu-viewport-status">{status}</div>}
    {hasSlot(tools) && <div className="iu-viewport-tools" role="group" aria-label={toolsLabel}>{tools}</div>}
    {hasSlot(metadata) && <div className="iu-viewport-meta">{metadata}</div>}
  </section>;
}

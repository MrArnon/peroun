import type { CSSProperties } from "react";
import type { SlideShape } from "../../api";
import { TableShape } from "./TableShape";
import { colour, num, TextBody } from "./TextBody";
import { type MediaRequest, usePicture } from "./usePicture";

type Picture = Extract<SlideShape, { kind: "picture" }>;
type Box = Extract<SlideShape, { kind: "box" }>;
// `k` is pixels per EMU; `ox`, `oy` the slide position of the box that holds the shape.
type Props = { shape: SlideShape; k: number; ox: number; oy: number; request: MediaRequest };

function place(s: SlideShape, k: number, ox: number, oy: number): CSSProperties {
  const turn = [
    s.rotation ? `rotate(${num(s.rotation)}deg)` : "",
    s.flipH ? "scaleX(-1)" : "",
    s.flipV ? "scaleY(-1)" : "",
  ]
    .filter(Boolean)
    .join(" ");
  return {
    left: (num(s.x) - ox) * k,
    top: (num(s.y) - oy) * k,
    width: num(s.w) * k,
    height: num(s.h) * k,
    transform: turn || undefined,
  };
}

const supportsViewBox = () =>
  typeof CSS !== "undefined" && CSS.supports?.("object-view-box", "inset(0%)") === true;

function cropStyle(crop: number[]): CSSProperties | undefined {
  const [l, t, r, b] = crop.map((v) => Math.min(Math.max(num(v), -1), 1));
  const w = 1 - l - r;
  const h = 1 - t - b;
  if (w <= 0.01 || h <= 0.01 || (!l && !t && !r && !b)) return undefined;
  if (supportsViewBox()) {
    const inset = [t, r, b, l].map((v) => `${v * 100}%`).join(" ");
    return { objectViewBox: `inset(${inset})` } as CSSProperties;
  }
  return {
    position: "absolute",
    width: `${100 / w}%`,
    height: `${100 / h}%`,
    left: `${(-l * 100) / w}%`,
    top: `${(-t * 100) / h}%`,
  };
}

function PictureShape({
  shape,
  style,
  request,
}: {
  shape: Picture;
  style: CSSProperties;
  request: MediaRequest;
}) {
  const picture = usePicture(request, shape.part);
  if (picture === "failed") {
    return (
      <div className="slide-shape slide-missing" style={style}>
        <span>Picture not shown</span>
      </div>
    );
  }
  return (
    <div className="slide-shape slide-picture" style={style}>
      {picture && <img alt="" src={picture.url} style={cropStyle(shape.crop)} />}
    </div>
  );
}

function boxStyle(s: Box, k: number): CSSProperties {
  const stroke = s.line && colour(s.line.colour);
  const width = s.line ? Math.max(1, num(s.line.width) * k) : 0;
  const radius = { roundRect: Math.min(num(s.w), num(s.h)) * k * 0.16667, ellipse: "50%" };
  return {
    backgroundColor: s.geometry === "line" ? undefined : colour(s.fill),
    border: stroke && s.geometry !== "line" ? `${width}px solid ${stroke}` : undefined,
    borderRadius:
      s.geometry === "roundRect" || s.geometry === "ellipse" ? radius[s.geometry] : undefined,
  };
}

function LineStroke({ s, k }: { s: Box; k: number }) {
  const stroke = s.line && colour(s.line.colour);
  if (!stroke || !s.line) return null;
  const w = num(s.w);
  const h = num(s.h);
  return (
    <div
      className="slide-stroke"
      style={{
        width: Math.hypot(w, h) * k,
        borderTop: `${Math.max(1, num(s.line.width) * k)}px solid ${stroke}`,
        transform: `rotate(${(Math.atan2(h, w) * 180) / Math.PI}deg)`,
      }}
    />
  );
}

export function ShapeBox({ shape, k, ox, oy, request }: Props) {
  const style = place(shape, k, ox, oy);
  switch (shape.kind) {
    case "box":
      return (
        <div className="slide-shape" style={{ ...style, ...boxStyle(shape, k) }}>
          {shape.geometry === "line" && <LineStroke s={shape} k={k} />}
          {shape.text && <TextBody text={shape.text} k={k} />}
        </div>
      );
    case "picture":
      return <PictureShape shape={shape} style={style} request={request} />;
    case "table":
      return (
        <div className="slide-shape" style={style}>
          <TableShape table={shape} k={k} />
        </div>
      );
    case "group":
      return (
        <div className="slide-shape" style={style}>
          {shape.shapes.map((child, i) => (
            <ShapeBox
              // biome-ignore lint/suspicious/noArrayIndexKey: shapes have no identity of their own
              key={i}
              shape={child}
              k={k}
              ox={num(shape.x)}
              oy={num(shape.y)}
              request={request}
            />
          ))}
        </div>
      );
    case "missing":
      return (
        <div className="slide-shape slide-missing" style={style}>
          <span>{shape.label}</span>
        </div>
      );
    default:
      return null;
  }
}

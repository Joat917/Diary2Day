export type ExportKind = "image" | "html" | "markdown";
export type ExportTarget = "file" | "share" | "gallery";

export interface ExportRequest {
  kind: ExportKind;
  target: ExportTarget;
  width: number;
  separate: boolean;
}

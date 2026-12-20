import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowDownToLine,
  FileWarning,
  FolderOpen,
  Pause,
  Play,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { api, errorMessage } from "../api";
import type { JobDetail, LogChunk, LogStream } from "../types";
import { t, type Locale } from "../i18n";
import { formatBytes, shortenHomePath } from "../utils";
import { CopyButton } from "./ui";

interface Props {
  detail: JobDetail;
  locale: Locale;
}

export function LogsTab({ detail, locale }: Props) {
  const [stream, setStream] = useState<LogStream>("stdout");
  const [live, setLive] = useState(true);
  const [autoScroll, setAutoScroll] = useState(true);
  const [filter, setFilter] = useState("");
  const [content, setContent] = useState("");
  const [meta, setMeta] = useState<
    Pick<LogChunk, "path" | "exists" | "fileSize" | "truncated">
  >({
    path: null,
    exists: false,
    fileSize: 0,
    truncated: false,
  });
  const [err, setErr] = useState<string | null>(null);

  const offsetRef = useRef<number | undefined>(undefined);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const label = detail.summary.label;

  useEffect(() => {
    offsetRef.current = undefined;
    setContent("");
    setErr(null);

    let cancelled = false;
    const poll = async () => {
      try {
        const chunk = await api.readJobLogs(label, stream, offsetRef.current);
        if (cancelled) return;
        offsetRef.current = chunk.offset;
        setMeta({
          path: chunk.path,
          exists: chunk.exists,
          fileSize: chunk.fileSize,
          truncated: chunk.truncated,
        });
        if (chunk.reset) {
          setContent(chunk.content);
        } else if (chunk.content) {
          setContent((prev) => {
            const combined = prev + chunk.content;
            return combined.length > 262_144
              ? combined.slice(combined.length - 262_144)
              : combined;
          });
        }
        setErr(null);
      } catch (e) {
        if (!cancelled) setErr(errorMessage(e));
      }
    };

    void poll();
    if (!live) {
      return () => {
        cancelled = true;
      };
    }

    const timer = window.setInterval(() => {
      void poll();
    }, 1500);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [label, stream, live]);

  const lines = useMemo(() => {
    if (!content) return [];
    const raw = content.replace(/\n$/, "").split("\n");
    const q = filter.trim().toLowerCase();
    if (!q) return raw.map((text, idx) => ({ num: idx + 1, text }));
    return raw
      .map((text, idx) => ({ num: idx + 1, text }))
      .filter((item) => item.text.toLowerCase().includes(q));
  }, [content, filter]);

  useEffect(() => {
    if (autoScroll && scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [lines.length, autoScroll]);

  return (
    <div className="flex h-full min-h-[440px] flex-col">
      {err && (
        <div className="mb-3 rounded-xl border border-rose-500/25 bg-rose-500/10 px-3.5 py-2 text-xs text-rose-600 dark:text-rose-300">
          {err}
        </div>
      )}

      {/* Unified Pro Console Frame */}
      <div className="flex flex-1 flex-col overflow-hidden rounded-2xl border border-black/10 bg-[#0d0f13] text-neutral-200 shadow-lg dark:border-white/10">
        {/* Console Chrome Bar */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/[0.08] bg-[#13161d] px-3.5 py-2">
          <div className="flex items-center gap-2.5">
            {/* Stream switcher */}
            <div className="inline-flex rounded-lg border border-white/10 bg-black/30 p-0.5">
              {(["stdout", "stderr"] as LogStream[]).map((s) => (
                <button
                  key={s}
                  onClick={() => setStream(s)}
                  className={`rounded-md px-2.5 py-0.5 font-mono text-[11px] font-medium transition ${
                    stream === s
                      ? "bg-white/15 text-white"
                      : "text-neutral-400 hover:text-neutral-200"
                  }`}
                >
                  {s}
                </button>
              ))}
            </div>

            {detail.sameLogStream && (
              <span className="rounded-md bg-white/[0.06] px-2 py-0.5 text-[10.5px] text-neutral-400">
                {t(locale, "sameLogStream")}
              </span>
            )}

            {meta.exists && (
              <span className="font-mono text-[11px] text-neutral-500 tabular-nums">
                {formatBytes(meta.fileSize)}
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            {/* Filter */}
            <div className="relative">
              <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3 w-3 -translate-y-1/2 text-neutral-500" />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder={t(locale, "filterLogs")}
                className="w-40 rounded-lg border border-white/10 bg-black/30 py-1 pr-6 pl-7 text-[11.5px] text-neutral-200 placeholder-neutral-500 outline-none focus:border-blue-500/60"
              />
              {filter && (
                <button
                  onClick={() => setFilter("")}
                  className="absolute top-1/2 right-1.5 -translate-y-1/2 text-neutral-500 hover:text-neutral-300"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>

            {/* Live Toggle */}
            <button
              onClick={() => setLive((v) => !v)}
              className={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition ${
                live
                  ? "border-emerald-500/30 bg-emerald-500/12 text-emerald-300"
                  : "border-white/10 bg-white/[0.04] text-neutral-400 hover:text-neutral-200"
              }`}
            >
              {live ? (
                <>
                  <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
                  <Pause className="h-3 w-3" />
                  {t(locale, "liveTail")}
                </>
              ) : (
                <>
                  <Play className="h-3 w-3" />
                  {t(locale, "paused")}
                </>
              )}
            </button>

            <button
              onClick={() => setAutoScroll((v) => !v)}
              className={`rounded-lg border p-1.5 transition ${
                autoScroll
                  ? "border-blue-500/30 bg-blue-500/15 text-blue-300"
                  : "border-white/10 bg-white/[0.04] text-neutral-400 hover:text-neutral-200"
              }`}
              title={t(locale, "autoScroll")}
            >
              <ArrowDownToLine className="h-3.5 w-3.5" />
            </button>

            {content && (
              <CopyButton
                text={content}
                className="border border-white/10 bg-white/[0.04] px-2 py-1 text-neutral-400 hover:bg-white/10 hover:text-white"
              />
            )}

            <button
              onClick={() => setContent("")}
              className="rounded-lg border border-white/10 bg-white/[0.04] p-1.5 text-neutral-400 transition hover:bg-white/10 hover:text-neutral-200"
              title={t(locale, "clearView")}
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>

            {meta.path && meta.exists && (
              <button
                onClick={() => void api.revealInFinder(meta.path!)}
                className="rounded-lg border border-white/10 bg-white/[0.04] p-1.5 text-neutral-400 transition hover:bg-white/10 hover:text-neutral-200"
                title={t(locale, "revealFinder")}
              >
                <FolderOpen className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        </div>

        {/* File path sub-bar */}
        {meta.path && (
          <div className="flex items-center justify-between border-b border-white/[0.06] bg-black/25 px-4 py-1.5 font-mono text-[11px] text-neutral-500">
            <span className="truncate" title={meta.path}>
              {shortenHomePath(meta.path)}
            </span>
            <div className="flex shrink-0 items-center gap-3 pl-2">
              {filter.trim() && (
                <span className="text-blue-400 tabular-nums">
                  {lines.length} matches
                </span>
              )}
              {meta.truncated && (
                <span className="text-amber-400">{t(locale, "truncatedNotice")}</span>
              )}
            </div>
          </div>
        )}

        {/* Log Body */}
        {!meta.path ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-2 p-10 text-center text-xs text-neutral-500">
            <FileWarning className="h-6 w-6 opacity-50" />
            <p className="max-w-sm leading-relaxed">{t(locale, "logNotConfigured")}</p>
          </div>
        ) : !meta.exists ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-1.5 p-10 text-center text-xs text-neutral-500">
            <span>{t(locale, "logNotCreated")}</span>
            <code className="rounded bg-white/[0.06] px-2 py-0.5 font-mono text-neutral-300">
              {shortenHomePath(meta.path)}
            </code>
          </div>
        ) : lines.length === 0 ? (
          <div className="flex flex-1 items-center justify-center p-10 font-mono text-xs text-neutral-600">
            {filter.trim()
              ? locale === "zh"
                ? "没有匹配当前关键字的日志行"
                : "No lines match the current filter"
              : locale === "zh"
              ? "日志文件当前为空"
              : "Log file is currently empty"}
          </div>
        ) : (
          <div
            ref={scrollRef}
            className="flex-1 overflow-auto py-3 font-mono text-[11.5px] leading-[1.65]"
          >
            {lines.map((item) => {
              const lower = item.text.toLowerCase();
              const isErrLine =
                lower.includes("error") ||
                lower.includes("fatal") ||
                lower.includes("panic") ||
                lower.includes("exception") ||
                lower.includes("failed");
              const isWarnLine = !isErrLine && lower.includes("warn");

              return (
                <div
                  key={item.num}
                  className={`flex px-4 transition-colors hover:bg-white/[0.035] ${
                    isErrLine
                      ? "bg-rose-500/[0.08] text-rose-200"
                      : isWarnLine
                      ? "bg-amber-500/[0.06] text-amber-200"
                      : "text-neutral-200"
                  }`}
                >
                  <span className="w-10 shrink-0 pr-3.5 text-right select-none text-neutral-600 tabular-nums">
                    {item.num}
                  </span>
                  <span className="whitespace-pre-wrap break-words">
                    {item.text || " "}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

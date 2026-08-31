import { useCallback, useEffect, useState } from "react";
import CodeMirror from "@uiw/react-codemirror";
import { python } from "@codemirror/lang-python";
import { api } from "../api";
import { ErrorBox, Spinner } from "../ui";

/**
 * Workspace file browser + editor. File list comes from the workspace
 * endpoint; contents go through /files?path= GET/PUT.
 */
export default function FilesEditor(props: {
  trackId: string;
  dayNumber: number;
  files: string[];
  onRefreshFiles: () => void;
  /** file requested externally (e.g. "Edit" on a workspace_exec action) */
  openPath?: string | null;
}) {
  const { trackId, dayNumber } = props;
  const [selected, setSelected] = useState<string | null>(null);
  const [content, setContent] = useState("");
  const [loading, setLoading] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [savedFlash, setSavedFlash] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [newPath, setNewPath] = useState("");

  const open = useCallback(
    (path: string) => {
      setSelected(path);
      setLoading(true);
      setError(null);
      setDirty(false);
      api
        .readWorkspaceFile(trackId, dayNumber, path)
        .then((f) => setContent(f.content))
        .catch((e) => setError(e instanceof Error ? e.message : String(e)))
        .finally(() => setLoading(false));
    },
    [trackId, dayNumber],
  );

  useEffect(() => {
    if (props.openPath) open(props.openPath);
  }, [props.openPath, open]);

  const save = async () => {
    if (!selected) return;
    setSaving(true);
    setError(null);
    try {
      await api.writeWorkspaceFile(trackId, dayNumber, selected, content);
      setDirty(false);
      setSavedFlash(true);
      setTimeout(() => setSavedFlash(false), 1500);
      props.onRefreshFiles();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  /** Open the path if it exists, create it (empty) otherwise. The workspace
   *  listing is shallow, so deeply nested files may not appear in the tree —
   *  this input doubles as an "open by path" box for them. */
  const createFile = async () => {
    const path = newPath.trim();
    if (!path) return;
    setError(null);
    try {
      await api.readWorkspaceFile(trackId, dayNumber, path);
    } catch {
      try {
        await api.writeWorkspaceFile(trackId, dayNumber, path, "");
        props.onRefreshFiles();
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
        return;
      }
    }
    setNewPath("");
    open(path);
  };

  const isPython = selected?.endsWith(".py") ?? false;

  return (
    <div className="files-editor">
      <div className="files-tree">
        <div className="row" style={{ marginBottom: 8 }}>
          <strong style={{ fontSize: 12 }}>Workspace files</strong>
          <span className="spacer" />
          <button
            className="btn small ghost"
            onClick={props.onRefreshFiles}
            aria-label="Refresh file list"
          >
            ↻
          </button>
        </div>
        {props.files.length === 0 ? (
          <p className="metric-label" style={{ margin: 0 }}>
            No files yet.
          </p>
        ) : (
          <ul className="file-list">
            {[...props.files].sort().map((f) => (
              <li key={f}>
                <button
                  className={`file-item ${selected === f ? "active" : ""}`}
                  onClick={() => open(f)}
                >
                  {f}
                </button>
              </li>
            ))}
          </ul>
        )}
        <div className="row" style={{ marginTop: 10, gap: 6 }}>
          <input
            className="input"
            style={{ flex: 1, minWidth: 0, fontSize: 11.5 }}
            placeholder="new/file/path.md"
            value={newPath}
            onChange={(e) => setNewPath(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void createFile();
            }}
            aria-label="New file path"
          />
          <button className="btn small" onClick={createFile} disabled={!newPath.trim()}>
            Open / new
          </button>
        </div>
      </div>

      <div className="files-pane">
        {error && (
          <div style={{ marginBottom: 8 }}>
            <ErrorBox error={error} />
          </div>
        )}
        {!selected ? (
          <p className="metric-label" style={{ margin: 0 }}>
            Select a file to view or edit it. Steps live in{" "}
            <code>steps/</code>, authored artifacts in <code>artifacts/</code>.
          </p>
        ) : loading ? (
          <div className="row">
            <Spinner /> <span className="metric-label">Loading {selected}…</span>
          </div>
        ) : (
          <>
            <div className="row" style={{ marginBottom: 8 }}>
              <code style={{ fontSize: 11.5 }}>{selected}</code>
              {dirty && <span className="chip amber">unsaved</span>}
              {savedFlash && <span className="saved-hint">Saved</span>}
              <span className="spacer" />
              <button
                className="btn small primary"
                onClick={save}
                disabled={saving || !dirty}
              >
                {saving && <Spinner />}
                Save
              </button>
            </div>
            <CodeMirror
              value={content}
              theme="dark"
              height="320px"
              extensions={isPython ? [python()] : []}
              onChange={(v) => {
                setContent(v);
                setDirty(true);
              }}
              basicSetup={{ foldGutter: false, highlightActiveLine: true }}
            />
          </>
        )}
      </div>
    </div>
  );
}

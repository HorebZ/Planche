import { useState } from "react";
import { Button } from "@/components/ui/button";
import { DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import type { PrioritySource } from "@/ipc/bindings.types";

export function IssuePriorityHeading() {
  return (
    <DialogHeader>
      <DialogTitle>Issue priority</DialogTitle>
      <DialogDescription>
        Choose a field and value in the source you want to update.
      </DialogDescription>
    </DialogHeader>
  );
}

export function IssuePrioritySource({
  scope,
  source,
  loading,
  saving,
  error,
  unavailable,
  onSave,
}: {
  scope: "Project" | "Organization";
  source: PrioritySource | null;
  loading: boolean;
  saving: boolean;
  error?: string;
  unavailable: string;
  onSave: (field: string, option: string | null) => void;
}) {
  const [fieldId, setFieldId] = useState("");
  const [edit, setEdit] = useState<string>();
  const field = source?.fields.find((field) => field.id === fieldId);
  const value = edit ?? field?.selected ?? "";
  const editable = Boolean(source?.can_update && !source.pending && !saving);
  const selectClass =
    "min-w-0 rounded-md border border-line bg-surface px-2 py-1 text-fg disabled:text-fg-3";

  return (
    <fieldset className="min-w-0 space-y-2 border-line border-t pt-3">
      <legend className="font-medium text-sm">
        {scope}
        {source ? ` · ${source.owner}` : ""}
      </legend>
      {error && (
        <p
          role="alert"
          className="text-danger text-sm"
        >
          {error}
        </p>
      )}
      {loading && !source && (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Loading fields…
        </p>
      )}
      {!loading && !source && !error && <p className="text-fg-3 text-sm">{unavailable}</p>}
      {source && source.fields.length === 0 && (
        <p className="text-fg-3 text-sm">No single-select fields available.</p>
      )}
      {source && source.fields.length > 0 && (
        <>
          {!source.can_update && <p className="text-fg-3 text-sm">Read-only</p>}
          {source.pending && (
            <p
              role="status"
              className="text-fg-3 text-sm"
            >
              Priority change pending…
            </p>
          )}
          <label className="grid gap-1 text-sm">
            <span>{scope} field</span>
            <select
              className={selectClass}
              value={field?.id ?? ""}
              onChange={(event) => {
                setFieldId(event.currentTarget.value);
                setEdit(undefined);
              }}
            >
              <option value="">Choose a field</option>
              {source.fields.map((available) => (
                <option
                  key={available.id}
                  value={available.id}
                >
                  {available.name} ·{" "}
                  {available.options.find((option) => option.id === available.selected)?.name ??
                    "Unset"}
                </option>
              ))}
            </select>
          </label>
          {field && (
            <div className="flex flex-wrap items-end gap-2">
              <label className="grid min-w-0 flex-1 gap-1 text-sm">
                <span>{scope} value</span>
                <select
                  className={selectClass}
                  value={value}
                  disabled={!editable}
                  onChange={(event) => setEdit(event.currentTarget.value)}
                >
                  <option value="">Unset</option>
                  {field.options.map((option) => (
                    <option
                      key={option.id}
                      value={option.id}
                    >
                      {option.name}
                    </option>
                  ))}
                </select>
              </label>
              {source.can_update && (
                <Button
                  size="sm"
                  disabled={!editable || value === (field.selected ?? "")}
                  onClick={() => {
                    onSave(field.id, value || null);
                    setEdit(undefined);
                  }}
                >
                  Save {scope.toLowerCase()} priority
                </Button>
              )}
            </div>
          )}
        </>
      )}
    </fieldset>
  );
}

import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/utils";

export interface ConfirmationCheckbox {
  label: string;
  hint?: string;
  defaultChecked?: boolean;
  checkedConfirmLabel?: string;
  checkedDescription?: string;
}

interface Confirmation {
  title: string;
  description: string;
  confirmLabel: string;
  checkbox?: ConfirmationCheckbox;
  onConfirm: (checked: boolean) => void;
}

export function useConfirmation() {
  const [confirmation, confirmAction] = useState<Confirmation | null>(null);

  return {
    confirmAction,
    confirmationDialog: confirmation && (
      <ConfirmationDialog
        confirmation={confirmation}
        onClose={() => confirmAction(null)}
      />
    ),
  };
}

function ConfirmationDialog({
  confirmation,
  onClose,
}: {
  confirmation: Confirmation;
  onClose: () => void;
}) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const id = useId();
  const [checked, setChecked] = useState(
    Boolean(confirmation.checkbox?.defaultChecked)
  );

  useEffect(() => {
    setChecked(Boolean(confirmation.checkbox?.defaultChecked));
  }, [confirmation]);

  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    dialog.showModal();
    cancelRef.current?.focus();
    return () => dialog.close();
  }, []);

  const close = () => {
    dialogRef.current?.close();
    onClose();
  };

  const checkbox = confirmation.checkbox;
  const activeDescription =
    checked && checkbox?.checkedDescription
      ? checkbox.checkedDescription
      : confirmation.description;
  const activeConfirmLabel =
    checked && checkbox?.checkedConfirmLabel
      ? checkbox.checkedConfirmLabel
      : confirmation.confirmLabel;

  return createPortal(
    <dialog
      ref={dialogRef}
      role="alertdialog"
      aria-labelledby={`${id}-title`}
      aria-describedby={`${id}-description`}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onContextMenu={(event) => event.stopPropagation()}
      className="m-auto w-[calc(100%-2rem)] max-w-sm overflow-y-auto overscroll-contain rounded-2xl border bg-card p-6 text-card-foreground shadow-lg backdrop:bg-foreground/30 backdrop:backdrop-blur-[2px]"
    >
      <h2 id={`${id}-title`} className="font-editorial text-lg font-semibold text-balance">
        {confirmation.title}
      </h2>
      <p id={`${id}-description`} className="mt-2 wrap-anywhere text-sm leading-relaxed text-muted-foreground">
        {activeDescription}
      </p>
      {checkbox && (
        <label
          htmlFor={`${id}-checkbox`}
          className={cn(
            "mt-4 flex cursor-pointer items-start gap-2.5 rounded-xl border px-3 py-2.5 text-sm transition-colors select-none",
            checked
              ? "border-destructive/40 bg-destructive/5 text-foreground"
              : "border-border bg-background/60 text-foreground hover:bg-secondary/50"
          )}
        >
          <input
            id={`${id}-checkbox`}
            type="checkbox"
            checked={checked}
            onChange={(event) => setChecked(event.target.checked)}
            className="mt-0.5 h-4 w-4 shrink-0 cursor-pointer rounded accent-destructive"
          />
          <span className="min-w-0">
            <span className="block font-medium leading-snug">{checkbox.label}</span>
            {checkbox.hint && (
              <span
                className={cn(
                  "mt-0.5 block text-xs leading-relaxed",
                  checked ? "text-destructive" : "text-muted-foreground"
                )}
              >
                {checkbox.hint}
              </span>
            )}
          </span>
        </label>
      )}
      <div className="mt-6 flex flex-wrap justify-end gap-2">
        <button
          ref={cancelRef}
          type="button"
          onClick={close}
          className="rounded-xl border bg-background/60 px-3.5 py-2 text-sm font-medium transition-colors hover:bg-secondary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          返回
        </button>
        <button
          type="button"
          onClick={() => {
            close();
            confirmation.onConfirm(checked);
          }}
          className="rounded-xl bg-destructive px-3.5 py-2 text-sm font-medium text-destructive-foreground transition-colors hover:bg-destructive/90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          {activeConfirmLabel}
        </button>
      </div>
    </dialog>,
    document.body
  );
}

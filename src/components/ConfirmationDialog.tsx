import { useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

interface Confirmation {
  title: string;
  description: string;
  confirmLabel: string;
  onConfirm: () => void;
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
        {confirmation.description}
      </p>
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
            confirmation.onConfirm();
          }}
          className="rounded-xl bg-destructive px-3.5 py-2 text-sm font-medium text-destructive-foreground transition-colors hover:bg-destructive/90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        >
          {confirmation.confirmLabel}
        </button>
      </div>
    </dialog>,
    document.body
  );
}

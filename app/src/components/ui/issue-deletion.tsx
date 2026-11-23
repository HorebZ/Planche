import { Button } from "@/components/ui/button";
import {
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { IssueDeletionConfirmation } from "@/ipc/bindings.types";

export function IssueDeletionContent({
  issue,
  submitting,
  error,
  onDelete,
}: {
  issue: IssueDeletionConfirmation;
  submitting: boolean;
  error?: string;
  onDelete: () => void;
}) {
  return (
    <>
      <DialogHeader>
        <DialogTitle>Delete GitHub issue</DialogTitle>
        <DialogDescription>
          Permanently delete{" "}
          <strong>
            {issue.repository} #{issue.number}
          </strong>{" "}
          and remove it from every Project that contains it. This action cannot be undone.
        </DialogDescription>
      </DialogHeader>
      <p className="break-words font-medium text-sm">{issue.title}</p>
      {error && (
        <p
          role="alert"
          className="break-words text-danger text-sm"
        >
          {error}
        </p>
      )}
      <DialogFooter>
        <DialogClose asChild>
          <Button variant="secondary">Cancel</Button>
        </DialogClose>
        <Button
          variant="danger"
          disabled={submitting}
          onClick={onDelete}
        >
          Delete issue on GitHub
        </Button>
      </DialogFooter>
    </>
  );
}

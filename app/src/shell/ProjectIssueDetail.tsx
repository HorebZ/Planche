import { useQuery } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { type ComponentProps, useState } from "react";
import { cardData } from "@/board/Card";
import { IssueActivity } from "@/board/IssueActivity";
import { IssueComments } from "@/board/IssueComments";
import { IssueDescription } from "@/board/IssueDescription";
import { statusTone } from "@/board/statusTone";
import { useActions } from "@/board/useActions";
import { useIssueLink } from "@/board/useIssueLink";
import { IssueDescriptionContent, IssueDescriptionEditor } from "@/components/ui/issue-description";
import { IssueDetail, IssueTitleEditor } from "@/components/ui/issue-detail";
import { notify } from "@/components/ui/toast";
import { type Board, commands, type ViewId } from "@/ipc/bindings.types";
import { errorMessage, projectQuery } from "@/ipc/queries";
import { IssueDeletionAction } from "./IssueDeletion";
import { IssueDependencies } from "./IssueDependencies";
import { IssueLabelsAction } from "./IssueLabels";
import { IssuePriorityAction } from "./IssuePriority";
import { IssuePublication } from "./IssuePublication";
import { IssueStateAction } from "./IssueState";
import { RemoveFromProject } from "./ProjectMembership";
import { IssueSubIssues } from "./SubIssues";

type Props = Pick<
  ComponentProps<typeof IssueDetail>,
  | "itemId"
  | "expanded"
  | "active"
  | "onExpandedChange"
  | "onOpenTab"
  | "onBack"
  | "onPrevious"
  | "onNext"
  | "onStatus"
  | "onAssign"
> & {
  board: Board | null;
  account: string | null;
  offline: boolean;
  viewId?: ViewId | null;
  contextNotice?: string;
};

export function ProjectIssueDetail(props: Props) {
  return (
    <ProjectDetail
      key={`${props.account}:${props.itemId}`}
      {...props}
    />
  );
}

function ProjectDetail({ board, account, offline, viewId = null, contextNotice, ...props }: Props) {
  const project = useQuery({ ...projectQuery(board?.project.id ?? ""), enabled: Boolean(board) });
  const actions = useActions(board?.project.id ?? "", viewId);
  const [edit, setEdit] = useState<{ field: "title" | "body"; value: string } | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const onOpenLink = useIssueLink(account ?? "");
  const column = board?.columns.find((column) =>
    column.cards.some((card) => card.item_id === props.itemId),
  );
  const card = column?.cards.find((card) => card.item_id === props.itemId);
  const canEditDraft = Boolean(
    account && project.data?.can_update && card?.kind === "draft" && card.id,
  );
  const startEdit = (field: "title" | "body", value: string) => {
    setEdit({ field, value });
    setError(null);
  };
  const cancelEdit = () => {
    setEdit(null);
    setError(null);
  };
  const saveDraft = async () => {
    if (!edit || !board || !card || !canEditDraft || saving) {
      return;
    }

    const title = edit.field === "title" ? edit.value.trim() : null;
    if (title === "") {
      return;
    }

    setSaving(true);
    setError(null);

    const result = await actions.run({
      type: "update_draft",
      project_id: board.project.id,
      item_id: card.item_id,
      title,
      body: edit.field === "body" ? edit.value : null,
    });

    setSaving(false);

    if (result.type === "accepted") {
      setEdit(null);
    } else {
      setError(result.type === "rejected" ? result.error.message : result.message);
    }
  };
  const notice = !board
    ? "This project is not available in the local cache. Sync, then try again."
    : !card
      ? "This item is no longer in the project. Return to the visible collection."
      : card.kind === "redacted"
        ? "This item's content is unavailable with your current access."
        : card.kind === "draft"
          ? "This is a project draft. It has no GitHub issue page yet."
          : card.kind === "pull_request"
            ? "Read this pull request's description and activity on GitHub."
            : undefined;

  return (
    <IssueDetail
      {...props}
      item={card ? cardData(card) : null}
      project={board?.project.title ?? "Project unavailable"}
      githubState={card?.kind === "issue" ? card.state : undefined}
      priorityAction={
        account && board && card?.kind === "issue" ? (
          <IssuePriorityAction
            account={account}
            content={card.id}
            offline={offline}
            project={{ id: board.project.id, item: card.item_id }}
          />
        ) : null
      }
      labelAction={
        account && card?.kind === "issue" ? (
          <IssueLabelsAction
            account={account}
            content={card.id}
            offline={offline}
          />
        ) : null
      }
      status={column ? { name: column.name, tone: statusTone(column.color, column.name) } : null}
      notice={[contextNotice, notice].filter(Boolean).join(" ") || undefined}
      editable={Boolean(card && card.kind !== "redacted")}
      onEditTitle={
        canEditDraft && card?.kind === "draft" && !edit
          ? () => startEdit("title", card.title)
          : undefined
      }
      titleEditor={
        card?.kind === "draft" && edit?.field === "title" ? (
          <IssueTitleEditor
            value={edit.value}
            onChange={(value) => setEdit({ field: "title", value })}
            onSave={() => void saveDraft()}
            onCancel={cancelEdit}
            saving={saving}
            error={error}
          />
        ) : undefined
      }
      onGitHub={
        card && card.kind !== "redacted" && board
          ? () => void openUrl("url" in card ? card.url : board.project.url)
          : undefined
      }
    >
      {account &&
        board &&
        project.data?.can_update &&
        card &&
        !card.pending &&
        (card.kind === "issue" || card.kind === "pull_request") && (
          <RemoveFromProject
            reference={`${card.repo} #${card.number}`}
            project={board.project}
            item={card.item_id}
            onRun={actions.run}
          />
        )}
      {account && board && card && (
        <IssuePublication
          account={account}
          context={`convert:${card.item_id}`}
          conversion={{ projectId: board.project.id, itemId: card.item_id }}
          showTrigger={
            canEditDraft &&
            !edit &&
            !saving &&
            !offline &&
            card.kind === "draft" &&
            card.body !== null &&
            !card.pending &&
            !card.edit_error
          }
        />
      )}
      {card?.kind === "draft" && card.pending ? (
        <p
          role="status"
          className="mt-7 text-fg-3 text-sm"
        >
          Draft changes saved locally · Waiting for GitHub sync
        </p>
      ) : null}
      {card?.kind === "draft" && card.edit_error ? (
        <p
          role="alert"
          className="mt-7 text-danger text-sm"
        >
          Could not update GitHub: {card.edit_error}. Your draft changes are saved locally. Edit to
          retry.
        </p>
      ) : null}
      {card?.kind === "draft" ? (
        edit?.field === "body" ? (
          <IssueDescriptionEditor
            value={edit.value}
            onChange={(value) => setEdit({ field: "body", value })}
            onSave={() => void saveDraft()}
            onCancel={cancelEdit}
            saving={saving}
            error={error}
            sourceUrl={board?.project.url}
            onOpenLink={onOpenLink}
          />
        ) : (
          <IssueDescriptionContent
            body={card.body ?? undefined}
            status={offline ? "offline" : card.body == null ? "error" : "ready"}
            message={
              card.body == null ? "Sync the project to load this draft's description." : undefined
            }
            onRetry={() => {
              if (board) {
                void commands
                  .refreshProject(board.project.id)
                  .catch((error) => notify(errorMessage(error), "error"));
              }
            }}
            onEdit={
              canEditDraft && !edit && card.body !== null
                ? () => startEdit("body", card.body ?? "")
                : undefined
            }
            sourceUrl={board?.project.url}
            onOpenLink={onOpenLink}
          />
        )
      ) : null}
      {card?.kind === "issue" && account ? (
        <div key={`${account}:${card.id}`}>
          <IssueDescription
            account={account}
            content={card.id}
            sourceUrl={card.url}
            offline={offline}
          />
          <IssueSubIssues
            account={account}
            content={card.id}
            repository={card.repo}
            offline={offline}
            summary={card.details?.sub_issues}
          />
          <IssueDependencies
            key={`dependency:${card.id}`}
            account={account}
            content={card.id}
            repository={card.repo}
            offline={offline}
          />
          <IssueActivity
            account={account}
            content={card.id}
            sourceUrl={card.url}
            offline={offline}
            blockedBy={card.details?.blocked_by}
            blocking={card.details?.blocking}
          />
          <IssueComments
            account={account}
            content={card.id}
            sourceUrl={card.url}
            offline={offline}
            onOpenLink={onOpenLink}
          />
          <IssueStateAction
            key={`state:${account}:${card.id}`}
            account={account}
            content={card.id}
            offline={offline}
          />
          <IssueDeletionAction
            account={account}
            content={card.id}
            offline={offline}
          />
        </div>
      ) : null}
    </IssueDetail>
  );
}

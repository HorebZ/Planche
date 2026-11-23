import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssuePriorityHeading, IssuePrioritySource } from "@/components/ui/issue-priority";
import { commands } from "@/ipc/bindings.types";
import { errorMessage, organizationPriorityKey } from "@/ipc/queries";

type UpdatePriority = { field: string; option: string | null };

export function IssuePriorityAction({
  account,
  content,
  offline,
  project,
}: {
  account: string;
  content: string;
  offline: boolean;
  project?: { id: string; item: string };
}) {
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const projectKey = ["project", project?.id, "priority", account, project?.item] as const;
  const organizationKey = organizationPriorityKey(account, content);
  const projectSource = useQuery({
    queryKey: projectKey,
    enabled: Boolean(project && open),
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: () =>
      project ? commands.projectIssuePriority(account, project.id, project.item) : null,
  });
  const organizationSource = useQuery({
    queryKey: organizationKey,
    enabled: open && !offline,
    staleTime: 0,
    retry: false,
    queryFn: async ({ signal }) => {
      const answer = await commands.organizationIssuePriority(account, content);
      signal.throwIfAborted();
      return answer;
    },
  });
  const projectEdit = useMutation({
    networkMode: "always",
    mutationFn: async ({ field, option }: UpdatePriority) => {
      if (!project) {
        return;
      }
      const result = await commands.dispatchIntent(account, {
        type: "set_project_priority",
        project_id: project.id,
        item_id: project.item,
        field_id: field,
        to: option,
      });
      if (result.type === "rejected") {
        throw result.error;
      }
      await Promise.all([
        client.invalidateQueries({ queryKey: projectKey }),
        client.invalidateQueries({ queryKey: ["board", project.id] }),
      ]);
    },
  });
  const organizationEdit = useMutation({
    networkMode: "always",
    mutationFn: async ({ field, option }: UpdatePriority) => {
      const result = await commands.dispatchIssueIntent(account, {
        type: "set_organization_priority",
        content_id: content,
        field_id: field,
        to: option,
      });
      if (result.type === "rejected") {
        throw result.error;
      }
      await client.invalidateQueries({ queryKey: organizationKey });
    },
  });

  const projectError = projectEdit.error ?? projectSource.error;
  const organizationError = organizationEdit.error ?? organizationSource.error;
  return (
    <Dialog
      open={open}
      onOpenChange={(open) => {
        projectEdit.reset();
        organizationEdit.reset();
        setOpen(open);
        if (open && project) {
          void client.invalidateQueries({ queryKey: projectKey });
        }
        if (open && !offline) {
          void client.invalidateQueries({ queryKey: organizationKey });
        }
      }}
    >
      <DialogTrigger asChild>
        <Button
          size="sm"
          variant="secondary"
        >
          Issue priority
        </Button>
      </DialogTrigger>
      <DialogContent>
        <IssuePriorityHeading />
        {project && (
          <IssuePrioritySource
            scope="Project"
            source={projectSource.data ?? null}
            loading={projectSource.isFetching}
            saving={projectEdit.isPending}
            error={projectError ? errorMessage(projectError) : undefined}
            unavailable="No Project fields available. Sync the Project to check again."
            onSave={(field, option) => projectEdit.mutate({ field, option })}
          />
        )}
        <IssuePrioritySource
          scope="Organization"
          source={offline || organizationSource.error ? null : (organizationSource.data ?? null)}
          loading={!offline && organizationSource.isFetching}
          saving={organizationEdit.isPending}
          error={!offline && organizationError ? errorMessage(organizationError) : undefined}
          unavailable={
            offline
              ? "Connect to GitHub to load organization fields."
              : "No organization source for this issue."
          }
          onSave={(field, option) => organizationEdit.mutate({ field, option })}
        />
      </DialogContent>
    </Dialog>
  );
}

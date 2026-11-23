import { DependenciesSection, DependencyList } from "@/components/ui/issue-dependencies";
import type { DependencyIssue } from "@/ipc/bindings.types";
import { Section } from "../kit";

const entry: DependencyIssue = {
  issue: {
    id: "I_example",
    repository: "example/api",
    number: 17,
    title: "Publish the release",
    url: "https://github.com/example/api/issues/17",
  },
  state: "closed",
  can_manage: false,
};

export function IssueDependenciesPreview() {
  return (
    <Section
      id="issue-dependencies"
      title="Issue dependencies"
    >
      {() => (
        <DependenciesSection
          expanded
          onToggle={() => {}}
        >
          <DependencyList
            title="Blocked by"
            entries={[entry]}
            unavailable
            loading={false}
            hasMore={false}
            loadingMore={false}
            busy={false}
            canRemove={() => false}
            onMore={() => {}}
            onOpen={() => {}}
            onRemove={() => {}}
          />
        </DependenciesSection>
      )}
    </Section>
  );
}

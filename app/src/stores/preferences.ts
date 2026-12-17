import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { DisplayProperty } from "@/components/ui/display-menu";
import type { ProjectTone } from "@/components/ui/sidebar";

type Theme = "system" | "light" | "dark";
export type ProjectLayout = "board" | "list" | "dependencies";
type ViewPreferences = {
  layout: ProjectLayout;
  collapsedGroups: string[];
  hiddenProperties?: DisplayProperty[];
};
type Preferences = {
  theme: Theme;
  highContrast: boolean;
  hiddenProjects: Record<string, string[]>;
  projectColors: Record<string, Record<string, ProjectTone>>;
  views: Record<string, ViewPreferences>;
  /** Groups of the pull request list the user opened or closed, by group id. */
  pullRequestGroups: Record<string, boolean>;
  setPullRequestGroupExpanded: (group: string, expanded: boolean) => void;
  setLayout: (context: string, layout: ProjectLayout) => void;
  setGroupExpanded: (context: string, group: string, expanded: boolean) => void;
  setPropertyVisible: (context: string, property: DisplayProperty, visible: boolean) => void;
  setTheme: (theme: Theme) => void;
  setHighContrast: (highContrast: boolean) => void;
  setProjectHidden: (account: string, id: string, hidden: boolean) => void;
  setProjectColor: (account: string, id: string, color: ProjectTone) => void;
};

export const usePreferences = create<Preferences>()(
  persist(
    (set) => ({
      theme: "system",
      highContrast: false,
      hiddenProjects: {},
      projectColors: {},
      views: {},
      pullRequestGroups: {},
      setPullRequestGroupExpanded: (group, expanded) =>
        set((state) => ({ pullRequestGroups: { ...state.pullRequestGroups, [group]: expanded } })),
      setPropertyVisible: (context, property, visible) =>
        set((state) => {
          const current = state.views[context] ?? { layout: "board", collapsedGroups: [] };
          const hidden = current.hiddenProperties ?? [];

          return {
            views: {
              ...state.views,
              [context]: {
                ...current,
                hiddenProperties: visible
                  ? hidden.filter((item) => item !== property)
                  : [...new Set([...hidden, property])],
              },
            },
          };
        }),
      setLayout: (context, layout) =>
        set((state) => ({
          views: {
            ...state.views,
            [context]: { ...(state.views[context] ?? { collapsedGroups: [] }), layout },
          },
        })),
      setGroupExpanded: (context, group, expanded) =>
        set((state) => {
          const current = state.views[context] ?? { layout: "board", collapsedGroups: [] };

          return {
            views: {
              ...state.views,
              [context]: {
                ...current,
                collapsedGroups: expanded
                  ? current.collapsedGroups.filter((id) => id !== group)
                  : [...new Set([...current.collapsedGroups, group])],
              },
            },
          };
        }),
      setTheme: (theme) => set({ theme }),
      setHighContrast: (highContrast) => set({ highContrast }),
      setProjectColor: (account, id, color) =>
        set((state) => ({
          projectColors: {
            ...state.projectColors,
            [account]: { ...state.projectColors[account], [id]: color },
          },
        })),
      setProjectHidden: (account, id, hidden) =>
        set((state) => ({
          hiddenProjects: {
            ...state.hiddenProjects,
            [account]: hidden
              ? [...new Set([...(state.hiddenProjects[account] ?? []), id])]
              : (state.hiddenProjects[account] ?? []).filter((item) => item !== id),
          },
        })),
    }),
    { name: "planche-ui-preferences" },
  ),
);

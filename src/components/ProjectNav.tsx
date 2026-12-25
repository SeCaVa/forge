import type { Project } from "../lib/api";
import { GROUPS, SECTION_ICON, sectionName, type Section } from "../lib/sections";
import { t } from "../i18n";
import NavItem from "./NavItem";

interface Props {
  project: Project;
  /** The section the project is at. */
  at: Section;
  /** Something else is on screen, the guide or the settings, and the project waits behind. */
  behind: boolean;
  onGo: (s: Section) => void;
}

/** The open project in the sidebar: whose name it is, and its sections in groups. */
export default function ProjectNav({ project, at, behind, onGo }: Props) {
  const item = (s: Section) => (
    <NavItem key={s} data-section={s} icon={SECTION_ICON[s]} here={!behind && at === s} waits={behind && at === s} onClick={() => onGo(s)}>
      {sectionName(s)}
    </NavItem>
  );
  return (
    <div className="nav-project" role="group" aria-label={project.manifest.name}>
      <p className="project-name">
        <strong title={project.manifest.name}>{project.manifest.name}</strong>
        <small>
          {t(`home.${project.manifest.game}`)}, {t(`project.base.${project.base}`)}
        </small>
      </p>
      {item("route")}
      {GROUPS.map((g) => (
        <div key={g.id} className="nav-group" role="group" aria-labelledby={`nav-${g.id}`}>
          <h2 id={`nav-${g.id}`}>{t(`nav.groups.${g.id}`)}</h2>
          {g.sections.map(item)}
        </div>
      ))}
    </div>
  );
}

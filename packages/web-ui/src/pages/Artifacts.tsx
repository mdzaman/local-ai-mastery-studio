import { IconBox } from "../icons";
import Placeholder from "./Placeholder";

export default function ArtifactsPage() {
  return (
    <Placeholder title="Artifacts" milestone="M6" icon={<IconBox size={28} />}>
      Every lab and capstone produces artefacts — command transcripts, authored
      documents, evaluation reports, exported model cards. This area will be
      the browsable archive of all of them, linked back to the day and step
      that produced each one, with integrity hashes so a portfolio claim can be
      backed by evidence. It arrives with the artifact store in Milestone 6.
    </Placeholder>
  );
}

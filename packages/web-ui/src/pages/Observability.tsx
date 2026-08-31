import { IconPulse } from "../icons";
import Placeholder from "./Placeholder";

export default function ObservabilityPage() {
  return (
    <Placeholder title="Observability" milestone="M5" icon={<IconPulse size={28} />}>
      This area will show traces, token counts and latency for every lab run —
      collected locally through the OpenTelemetry collector, Langfuse and
      Phoenix stacks whose ports are already reserved on the Services page.
      Nothing is built here yet; when the compose stacks ship in Milestone 5,
      run telemetry will appear without any cloud dependency.
    </Placeholder>
  );
}

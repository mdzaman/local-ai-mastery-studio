import { IconShield } from "../icons";
import Placeholder from "./Placeholder";

export default function SecurityPage() {
  return (
    <Placeholder title="Security" milestone="M5" icon={<IconShield size={28} />}>
      This area will surface the Studio&apos;s security posture in one place:
      the allowlisted command catalog (no arbitrary shell, ever), loopback
      binding status for every service, Keychain-backed secret storage, and an
      audit log of every privileged action the daemon performed on your behalf.
      The enforcement already exists in the Rust core; the dashboard view lands
      in Milestone 5.
    </Placeholder>
  );
}

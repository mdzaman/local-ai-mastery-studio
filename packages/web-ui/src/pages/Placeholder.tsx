import { ReactNode } from "react";
import { PageHead } from "../ui";

export default function Placeholder(props: {
  title: string;
  milestone: string;
  icon: ReactNode;
  children: ReactNode;
}) {
  return (
    <>
      <PageHead title={props.title} />
      <div className="empty-state" style={{ padding: "56px 24px" }}>
        <div style={{ color: "var(--muted)", marginBottom: 12 }}>{props.icon}</div>
        <h3>
          Lands in {props.milestone}
        </h3>
        <p>{props.children}</p>
      </div>
    </>
  );
}

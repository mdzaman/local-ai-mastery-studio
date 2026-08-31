import { Link } from "react-router-dom";
import { PageHead } from "../ui";

export default function NotFound() {
  return (
    <>
      <PageHead title="Not found" />
      <div className="empty-state">
        <h3>This page does not exist</h3>
        <p>
          <Link to="/">Back to Home</Link>
        </p>
      </div>
    </>
  );
}

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { connect } from "./api";
import { App } from "./App";
import "./styles.css";

const root = createRoot(document.getElementById("root")!);
connect().then(
  (api) => root.render(<StrictMode><App api={api} /></StrictMode>),
  (error: Error) => root.render(<p className="stranded">{error.message}</p>),
);

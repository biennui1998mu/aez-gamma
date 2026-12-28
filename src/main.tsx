import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { connect } from "./api";
import { App } from "./App";
import { Broken } from "./Broken";
import "@fontsource-variable/big-shoulders-stencil/wght.css";
import "@fontsource-variable/big-shoulders/wght.css";
import "./styles.css";

const root = createRoot(document.getElementById("root")!);
connect().then(
  (api) => root.render(<StrictMode><Broken api={api}><App api={api} /></Broken></StrictMode>),
  (error: Error) => root.render(<p className="stranded">{error.message}</p>),
);

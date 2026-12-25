import Image from "next/image";

const AGENTS = [
  { name: "Claude Code", logo: "claude-code.svg", limits: "Yes", asks: "Yes, after one command" },
  { name: "Codex", logo: "codex.png", limits: "Yes", asks: "Yes, after one command" },
  { name: "OpenCode", logo: "opencode.svg", limits: "No", asks: "No" },
  { name: "Antigravity", logo: "antigravity.png", limits: "No", asks: "No" },
];

const Cell = ({ children }: { children: string }) => <td className={children === "No" ? "no" : undefined}>{children}</td>;

export function Agents() {
  return (
    <section id="agents">
      <h2>Works with four agents.</h2>
      <p>Nothing to set up: dynmac reads what they already save on your Mac.</p>
      <table>
        <thead>
          <tr><th scope="col">Agent</th><th scope="col">Tasks and tokens</th><th scope="col">Limits</th><th scope="col">&quot;Needs you&quot; alerts</th></tr>
        </thead>
        <tbody>
          {AGENTS.map(({ name, logo, limits, asks }) => (
            <tr key={name}>
              <th scope="row"><i><Image src={`/logos/${logo}`} alt="" width={28} height={28} /></i>{name}</th>
              <Cell>Yes</Cell><Cell>{limits}</Cell><Cell>{asks}</Cell>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

import type { ButtonHTMLAttributes, ReactNode } from "react";

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "className"> {
  icon: string;
  /** It is what is on screen. */
  here: boolean;
  /** It is what waits behind what is on screen. */
  waits?: boolean;
  children: ReactNode;
}

/** One of the places the sidebar takes to. */
export default function NavItem({ icon, here, waits, children, ...rest }: Props) {
  return (
    <button className={here ? "nav active" : waits ? "nav waits" : "nav"} aria-current={here ? "page" : undefined} {...rest}>
      <span className="nav-icon" aria-hidden>
        {icon}
      </span>
      <span>{children}</span>
    </button>
  );
}

interface IconProps {
  size?: number;
}

function base(size: number | undefined) {
  return {
    width: size ?? 16,
    height: size ?? 16,
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.4,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
}

export const IconHome = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="M2.5 6.5 8 2l5.5 4.5V13a1 1 0 0 1-1 1h-3v-4h-3v4h-3a1 1 0 0 1-1-1V6.5Z" />
  </svg>
);

export const IconWrench = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="M9.5 2.5a3.5 3.5 0 0 0-3.3 4.6L2.5 10.8a1.4 1.4 0 0 0 2 2l3.7-3.7a3.5 3.5 0 0 0 4.6-4.3L10.5 7 9 5.5l2.2-2.3a3.5 3.5 0 0 0-1.7-.7Z" />
  </svg>
);

export const IconTracks = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="M2.5 3.5h11M2.5 8h11M2.5 12.5h7" />
    <circle cx="13" cy="12.5" r="1.4" />
  </svg>
);

export const IconChip = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <rect x="4" y="4" width="8" height="8" rx="1.5" />
    <path d="M6 1.5v2.5M10 1.5v2.5M6 12v2.5M10 12v2.5M1.5 6H4M1.5 10H4M12 6h2.5M12 10h2.5" />
  </svg>
);

export const IconNetwork = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <circle cx="8" cy="3.5" r="1.8" />
    <circle cx="3.5" cy="12" r="1.8" />
    <circle cx="12.5" cy="12" r="1.8" />
    <path d="M7 5 4.3 10.4M9 5l2.7 5.4M5.3 12h5.4" />
  </svg>
);

export const IconFlask = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="M6.5 2h3M7 2v4l-3.6 6a1.5 1.5 0 0 0 1.3 2.3h6.6a1.5 1.5 0 0 0 1.3-2.3L9 6V2" />
    <path d="M5 10.5h6" />
  </svg>
);

export const IconPulse = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="M1.5 8h3l1.5-4 3 8L10.5 8h4" />
  </svg>
);

export const IconShield = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="M8 1.5 13 3.5v4c0 3.3-2.1 5.7-5 7-2.9-1.3-5-3.7-5-7v-4L8 1.5Z" />
    <path d="m5.8 8 1.6 1.6 2.8-3" />
  </svg>
);

export const IconBox = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="m8 1.8 5.5 3v6.4l-5.5 3-5.5-3V4.8l5.5-3Z" />
    <path d="M2.5 4.8 8 7.8l5.5-3M8 7.8v6.4" />
  </svg>
);

export const IconGear = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <circle cx="8" cy="8" r="2.2" />
    <path d="M8 1.8v1.9M8 12.3v1.9M1.8 8h1.9M12.3 8h1.9M3.6 3.6l1.4 1.4M11 11l1.4 1.4M12.4 3.6 11 5M5 11l-1.4 1.4" />
  </svg>
);

export const IconChevron = ({ size }: IconProps) => (
  <svg {...base(size)}>
    <path d="m6 3.5 4.5 4.5L6 12.5" />
  </svg>
);

export const IconExternal = ({ size }: IconProps) => (
  <svg {...base(size ?? 12)}>
    <path d="M6.5 3.5H3.5a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V9.5M9.5 2.5h4v4M13 3 7.5 8.5" />
  </svg>
);

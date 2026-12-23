/** where each tuft of grass stands, so that a gust reaches them one after the other */
const grass = [
  [20, "M-32.4 806L-27.6 778L-36 760L-24 769.6L-16.8 748L-15.6 775.6L-3.6 763.6L-9.6 782.8L-3.6 806Z"],
  [57, "M32.4 806L42 776.8L33.6 752.8L48 769.6L52.8 736L60 769.6L73.2 752.8L66 779.2L81.6 773.2L70.8 806Z"],
  [235, "M230.4 815.2L220.8 786.4L204 768.4L219.6 775.6L214.8 751.6L228 778L231.6 746.8L238.8 774.4L255.6 760L246 786.4L268.8 776.8L248.4 799.6L246 818.8Z"],
  [590, "M561.6 806L574.8 778L567.6 760L582 774.4L586.8 743.2L592.8 769.6L610.8 752.8L598.8 780.4L620.4 773.2L603.6 806Z"],
  [664, "M642 806L651.6 779.2L645.6 768.4L660 775.6L667.2 751.6L668.4 780.4L684 767.2L676.8 791.2L685.2 806Z"],
] as const;

const twigs = [
  [165, "M171.6 860.8L166.8 832L153.6 818.8M166.8 834.4L177.6 822.4M166.8 845.2L151.2 835.6"],
  [470, "M464.4 911.2L472.8 886L469.2 864.4M472.8 887.2L486 875.2M468 899.2L454.8 886"],
  [630, "M624 821.2L630 798.4L626.4 782.8M630 800.8L640.8 791.2"],
] as const;

/** a caracara on a mandacaru, cut like the cover of a cordel; the sky is whatever is behind it */
export function Woodcut({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 696 775"
      preserveAspectRatio="xMidYMax meet"
      aria-hidden
      className={`overflow-visible fill-(--text-on-accent) ${className}`}
    >
      <g transform="translate(0 -225)">
        {grass.map(([x, path]) => (
          <path key={x} d={path} style={gust(x)} className={swaying} />
        ))}
        <path d="M320.4 835.6L324 683.2L320.4 650.8L290.4 648.4L268.8 640L250.8 624.4L240 601.6L235.2 571.6L236.4 497.2L234 479.2L238.8 463.6L249.6 454L265.2 455.2L276 466L279.6 482.8L278.4 564.4L283.2 586L295.2 596.8L321.6 600.4L319.2 446.8L322.8 424L332.4 409.6L346.8 403.6L362.4 407.2L373.2 420.4L378 440.8L375.6 535.6L398.4 534.4L414 526L421.2 509.2L420 440.8L423.6 426.4L434.4 418L447.6 419.2L459.6 430L463.2 446.8L460.8 515.2L454.8 541.6L442.8 560.8L424.8 575.2L404.4 582.4H376.8L380.4 694L378 742L385.2 834.4Z" />
        <path
          className="fill-(--text-primary)"
          d="M337.2 432.4L343.2 424L342 502L337.2 526L334.8 478ZM339.6 559.6L344.4 550L345.6 626.8L340.8 652L338.4 610ZM342 691.6L348 673.6L350.4 754L344.4 779.2L343.2 734.8ZM253.2 475.6L258 469.6V545.2L253.2 564.4L250.8 527.2ZM270 607.6L282 617.2L302.4 623.2L306 629.2L286.8 626.8L273.6 618.4ZM436.8 440.8L441.6 434.8L440.4 499.6L435.6 515.2L434.4 486.4Z"
        />
        <Caracara />
        <path d="M-2000 797.2H-109.2L-57.6 792.4L-19.2 797.2L16.8 790L55.2 794.8L98.4 785.2L139.2 788.8L169.2 782.8L208.8 790L255.6 787.6L294 796L337.2 791.2L376.8 797.2L422.4 788.8L466.8 791.2L506.4 784L552 788.8L590.4 782.8L631.2 792.4L672 786.4L712.8 794.8L750 790H2700V1010H-2000Z" />
        <path
          className="fill-(--text-primary)"
          d="M-12 836.8L38.4 832L108 834.4L144 840.4L80.4 839.2L32.4 838ZM163.2 816.4L200.4 812.8L253.2 816.4L228 820L188.4 817.6ZM414 826L456 820L517.2 822.4L547.2 828.4L488.4 827.2L450 826ZM572.4 852.4L608.4 845.2L673.2 846.4L690 851.2L631.2 850ZM72 887.2L115.2 876.4L178.8 875.2L208.8 878.8L164.4 881.2L121.2 882.4ZM253.2 912.4L298.8 899.2L357.6 896.8L414 901.6L366 902.8L304.8 905.2ZM459.6 878.8L501.6 870.4L546 871.6L514.8 876.4ZM507.6 940L566.4 926.8H643.2L690 932.8H628.8L566.4 934ZM-45.6 943.6L-2.4 936.4L40.8 940L4.8 941.2Z"
        />
        <g className="fill-none stroke-(--text-primary) stroke-[4.8]">
          {twigs.map(([x, path]) => (
            <path key={x} d={path} style={gust(x)} className={swaying} />
          ))}
        </g>
      </g>
    </svg>
  );
}

/** the head and the wings overlap the body, so that no gap opens when they turn */
function Caracara() {
  return (
    <g className="motion-safe:animate-hop">
      <g transform="translate(-12 1)">
        <path className={flapping} d={wing} />
      </g>
      <path
        className="fill-none stroke-(--text-on-accent) stroke-6 [stroke-linecap:square] [stroke-linejoin:bevel]"
        d="M343.2 379.6L340.8 400M340.8 400L331.2 404.8M340.8 400L350.4 404.8M358.8 382L357.6 402.4M357.6 402.4L367.2 408.4M357.6 402.4L351.6 407.2"
      />
      <path d="M318 344.8L322 334L336 328L350.4 329.2L362.4 338.8L376.8 350.8L387.6 368.8L406.8 392.8L402 398.8L386.4 394L368.4 383.2L346.8 384.4L330 378.4L320.4 365.2Z" />
      <path
        className="fill-(--text-primary)"
        d="M333.6 347.2L344.4 350.8L354 361.6L345.6 360.4L338.4 355.6Z"
      />
      <g className="origin-[336px_342px] motion-safe:animate-look">
        <path d="M308.4 348.4L297.6 344.8L300 334L312 325.6L314.4 316L324 310L322.8 305.2L336 307.6L346.8 313.6L350.4 329.2L352 338L342 347L326 350L318 344.8L309.6 342.4Z" />
        <path
          className="fill-(--text-primary)"
          d="M315.6 325.6L326.4 319.6L338.4 322L340.8 329.2L330 332.8L324 344.8L319.2 337.6L309.6 338.8L308.4 335.2Z"
        />
        <path
          className="origin-center transform-fill motion-safe:animate-blink"
          d="M326.4 324.4H331.2V328L326.4 329.2Z"
        />
      </g>
      <g className={flapping}>
        <path d={wing} />
        <path
          className="fill-none stroke-(--text-primary) stroke-[3.6]"
          d="M354 344.8L366 355.6L374.4 372.4"
        />
      </g>
    </g>
  );
}

const wing = "M346 338L362.4 338.8L376.8 350.8L387.6 368.8L400 386L382 382L364 370L350 354Z";
const flapping = "origin-[352px_343px] motion-safe:animate-flap";
const swaying = "origin-bottom transform-fill motion-safe:animate-sway";

function gust(x: number) {
  return { animationDelay: `${x / 500}s` };
}

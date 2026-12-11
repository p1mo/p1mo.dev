const clock = document.querySelector<HTMLElement>('[data-clock]');

if (clock) {
    const fmt = new Intl.DateTimeFormat(undefined, {
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hour12: false,
    });

    const tick = (): void => {
        clock.textContent = fmt.format(new Date());
    };

    tick();
    setInterval(tick, 1000);
}
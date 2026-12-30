#include <libproc.h>
#include <mach/mach_time.h>
#include <stdio.h>
#include <stdlib.h>

// Observe only the benchmark child that the harness launched.
int main(int argc, char **argv) {
    if (argc != 2) return 1;
    struct rusage_info_v6 r;
    mach_timebase_info_data_t tb;
    if (proc_pid_rusage(atoi(argv[1]), RUSAGE_INFO_V6, (rusage_info_t *)&r)
        || mach_timebase_info(&tb) != KERN_SUCCESS) return 1;
    double cpu = (r.ri_user_time + r.ri_system_time) * (double)tb.numer / tb.denom / 1e9;
    printf("%.9f %llu %llu %llu\n", cpu, r.ri_resident_size, r.ri_phys_footprint,
           r.ri_energy_nj);
}

#include <iostream>
#include <iomanip>
#include "phd.h"
#include "guide_algorithm_lowpass_math.h"
#include "zfilterfactory.h"
#include "gaussian_process_guider.h"

struct GuideAlgorithmIdentity { double result(double); };
struct GuideAlgorithmZFilter {
    std::vector<double> m_xcoeff, m_ycoeff, m_xv, m_yv;
    double m_gain, m_minMove, m_sumCorr;
    double result(double);
};
#include "identity.inc"
#include "zfilter.inc"

void filters() {
    GuideAlgorithmIdentity id;
    for (double x : {0.,1.5,-3.7,1e6,-0.})
        std::cout << "id,0,0," << x << ',' << id.result(x) << ",0\n";
    for (double factor : {1.,1.49,1.5,2.,4.}) {
        ZFilterFactory f(factor < 1.5 ? BUTTERWORTH : BESSEL,4,4*factor);
        GuideAlgorithmZFilter z{f.xcoeffs,f.ycoeffs,std::vector<double>(5),
                                 std::vector<double>(5),f.gain(),.1,0};
        WindowedAxisStats a, b(10);
        int ta,tb,rejects;
        guide_lowpass::Reset(a,ta,10);
        guide_lowpass2::Reset(b,tb,rejects);
        for(int i=0;i<64;++i) {
            double x=i==0 ? 1 : i<6 ? 0 : ((i*23)%37-18)/16.;
            double min=i<20 ? .25 : .125;
            double weight=i<30 ? 5 : 0, pct=i<40 ? 80 : 120;
            z.m_minMove=i<21 ? .1 : 0;
            auto lp=guide_lowpass::Compute(a,ta,weight,min,x);
            auto lp2=guide_lowpass2::Compute(b,tb,rejects,pct,min,x);
            if(factor==1) {
                std::cout<<"lp,"<<weight<<','<<min<<','<<x<<','<<lp.value<<','<<a.GetCount()<<'\n';
                std::cout<<"lp2,"<<pct<<','<<min<<','<<x<<','<<lp2.value<<','<<b.GetCount()<<'\n';
            }
            std::cout<<"z,"<<factor<<','<<z.m_minMove<<','<<x<<','<<z.result(x)<<",0\n";
        }
    }
}

void pec(bool rollover) {
    using G = GaussianProcessGuider;
    G::guide_parameters p;
    p.control_gain_=.6; p.min_move_=.2; p.prediction_gain_=.5;
    p.min_periods_for_inference_=2; p.min_periods_for_period_estimation_=2;
    p.points_for_approximation_=100; p.compute_period_=true;
    p.SE0KLengthScale_=700; p.SE0KSignalVariance_=20;
    p.PKLengthScale_=10; p.PKSignalVariance_=20;
    p.SE1KLengthScale_=25; p.SE1KSignalVariance_=10; p.PKPeriodLength_=200;
    G g(p);
    if(rollover) {
        for(int dt : {1,2,3}) {
            g.reset();
            g.SetLearningRate(1);
            for(int t=0;t<=32400;t+=dt) {
                double x=std::sin(2*M_PI*t/(t<11520 ? 320 : 256));
                g.inject_data_point(t,x,100,0);
            }
            g.get_last_point().timestamp=32400;
            g.UpdateGP(32400);
            std::cout<<dt<<','<<g.get_number_of_measurements()<<','
                     <<g.GetGPHyperparameters()[PKPeriodLength]<<'\n';
        }
        return;
    }
    for(int i=0;i<141;++i) {
        int t=i*5;
        ManualClock::current=ManualClock::time_point{}+std::chrono::seconds(t);
        double x=0.4*std::sin(i*.18)+.05, snr=i%8 ? 12 : 2;
        bool dark=i==9 || i==40 || i==88 || i==89;
        if(i==92) g.GuidingDithered(4,2);
        if(i==94) g.GuidingDitherSettleDone(true);
        if(i==108) g.GuidingDithered(-4,2);
        if(i==109) g.GuidingDitherSettleDone(false);
        if(i==135) g.reset();
        double out=dark ? g.deduceResult(5) : g.result(x,snr,5);
        std::cout<<t<<','<<x<<','<<snr<<','<<dark<<','<<out<<','<<g.GetGPHyperparameters()[PKPeriodLength]<<'\n';
    }
}
int main(int argc,char** argv) {
    std::cout<<std::setprecision(17);
    if(std::string(argv[1])=="filters") filters(); else pec(std::string(argv[1])=="rollover");
}

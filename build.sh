#!/bin/sh

Help()
{
   # Display Help
   echo "Syntax: ./build.sh [-p <tag>|-n|-h]"
   echo "options:"
   echo "  -h     Print this Help."
   echo "  -n     Do not prune intermediate images."
   echo "  -p     Push to ECR with provided tag."
   echo "  -r     Trigger a service refresh of provided environment (live or pre?)."
   echo 
   echo "NOTE: There is no linking of what is pushed and what is refreshed."
   echo "      It's up to you to know that what you're refreshing uses what you pushed."
   echo 
   echo "AWS: The AWS CLI is used for pushing and refreshing services. Standard AWS credential locations will be used."
   echo
}

# to avoid having aws as a requirement, we dockerize all aws calls (specifically for build server)
alias awsd="docker run --rm -i -v ~/.aws:/root/.aws -e AWS_PROFILE -e AWS_DEFAULT_PROFILE -e AWS_ACCESS_KEY_ID -e AWS_SECRET_ACCESS_KEY amazon/aws-cli"

#defaults
prune=1
push=0
deploy=0
while getopts "hnp:r:" flag
do
    case "${flag}" in
        n) prune=0;;
        p) push=1; tag=$OPTARG;;
        r) deploy=1; cluster=$OPTARG;;
        h) Help
          exit;;
        \?) Help
          exit;;
    esac
done

if [ -z $NPM_TOKEN ]
then 
  echo "NPM_TOKEN must be set"
  exit 1
fi
echo "Building Base Image"
docker build -t step-defi-ingestor --build-arg NPM_TOKEN=${NPM_TOKEN} . || { echo "Build services docker failed"; exit 3; }

if [ $prune -eq 1 ] 
then
  echo "Pruning"
  docker system prune -f || (echo "Prune failed" && exit 4)
fi

if [ $push -eq 1 ] 
then
  echo "Pushing"
  awsd ecr get-login-password --region eu-north-1 | docker login --username AWS --password-stdin $ecr_pw 878626956398.dkr.ecr.eu-north-1.amazonaws.com || { echo "AWS ECR login failed"; exit 4; }
  
  docker tag step-defi-ingestor:latest 878626956398.dkr.ecr.eu-north-1.amazonaws.com/step-defi-ingestor:$tag
  docker push 878626956398.dkr.ecr.eu-north-1.amazonaws.com/step-defi-ingestor:$tag

  docker logout 878626956398.dkr.ecr.eu-north-1.amazonaws.com
  
  if [ $deploy -eq 1 ]
  then
    echo "Triggering deployment"
    awsd ecs update-service --cluster "${cluster}-api-cluster" --service "${cluster}-api-services-markets-service" --force-new-deployment --region eu-north-1 > /dev/null
  fi
fi

echo "Done"
